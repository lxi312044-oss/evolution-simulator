import { creatureShape, drawCreature, drawPlantSprite } from "./sprites";

export type Kind = "plant" | "herbivore" | "carnivore";
type Id = [number, number];
type Sprite = [number, number, number, number, number, number, number];
export const species = { plant: "植物", herbivore: "草食", carnivore: "肉食" };

export class EcosystemMap {
  private zoom = 1;
  private offset = [0, 0];
  private selection?: Id;
  private removed = false;
  private hits: { id: Id; kind: Kind; x: number; y: number; radius: number }[] = [];
  private detailOpen?: boolean;
  private drag?: { x: number; y: number; dx: number; dy: number; moved: boolean };
  /** The camera keeps the selected individual in the middle while it moves (display only). */
  private follow = true;
  /** Dragging the map pauses following until an individual is selected again. */
  private followPaused = false;
  private context: CanvasRenderingContext2D;
  private world?: { width: number; height: number };
  /** Issue #87: the opposite edges of the world meet; the map scrolls around them. */
  private wrap = false;

  constructor(private canvas: HTMLCanvasElement, private list: HTMLSelectElement,
    private detail: HTMLElement, private redraw: () => void) {
    this.context = canvas.getContext("2d")!;
    canvas.addEventListener("wheel", e => {
      e.preventDefault();
      this.scale(e.deltaY < 0 ? 1.25 : 0.8, ...this.point(e));
    }, { passive: false });
    canvas.addEventListener("pointerdown", e => {
      if (e.button !== 0) return;
      const [x, y] = this.point(e);
      this.drag = { x, y, dx: this.offset[0], dy: this.offset[1], moved: false };
      canvas.setPointerCapture(e.pointerId);
    });
    canvas.addEventListener("pointermove", e => {
      if (!this.drag || this.zoom === 1) return;
      const [x, y] = this.point(e);
      const drag = this.drag;
      if (!drag.moved && Math.hypot(x - drag.x, y - drag.y) < 5) return;
      drag.moved = true;
      this.followPaused = true;
      this.offset = [drag.dx + x - drag.x, drag.dy + y - drag.y];
      this.clamp();
      redraw();
    });
    canvas.addEventListener("pointerup", e => {
      if (this.drag && !this.drag.moved) this.pick(...this.point(e));
      this.drag = undefined;
    });
    canvas.addEventListener("pointercancel", () => { this.drag = undefined; });
    list.onchange = () => {
      const [index, generation] = list.value.split(":").map(Number);
      this.selection = [index, generation];
      this.removed = false;
      this.followPaused = false;
      redraw();
    };
  }

  private point(e: MouseEvent): [number, number] {
    const box = this.canvas.getBoundingClientRect();
    const x = (e.clientX - box.left - this.canvas.clientLeft) * this.canvas.width / this.canvas.clientWidth;
    const y = (e.clientY - box.top - this.canvas.clientTop) * this.canvas.height / this.canvas.clientHeight;
    return [x, y];
  }

  scale(factor: number, x = this.canvas.width / 2, y = this.canvas.height / 2) {
    const next = Math.max(1, Math.min(12, this.zoom * factor));
    const ratio = next / this.zoom;
    this.offset = [x - (x - this.offset[0]) * ratio, y - (y - this.offset[1]) * ratio];
    this.zoom = next;
    this.clamp();
    this.redraw();
  }

  private clamp() {
    if (this.wrap) {
      // Around the seams: keep each offset within one world width of the canvas origin.
      this.offset = this.offset.map((v, i) => {
        const span = this.zoom * (i ? this.canvas.height : this.canvas.width);
        const m = ((v % span) + span) % span;
        return m === 0 ? 0 : m - span;
      });
      return;
    }
    this.offset = this.offset.map((v, i) =>
      Math.max((1 - this.zoom) * (i ? this.canvas.height : this.canvas.width), Math.min(0, v)));
  }

  center() {
    this.zoom = 1;
    this.offset = [0, 0];
    this.followPaused = true;
    this.redraw();
  }

  /** Turn camera following on or off (the checkbox next to the map tools). */
  setFollow(on: boolean) {
    this.follow = on;
    this.followPaused = false;
    this.redraw();
  }

  /** Put world position (x, y) in the middle of the canvas at the current zoom. */
  private aim(x: number, y: number) {
    if (!this.world) return;
    const { width, height } = this.canvas;
    this.offset = [width / 2 - x * width / this.world.width * this.zoom,
      height / 2 - y * height / this.world.height * this.zoom];
    this.clamp();
  }

  /** Select an entity and zoom to it; false when it no longer exists (Issue #67). */
  focus(id: Id, inspect: (index: number, generation: number) => string): boolean {
    const data = JSON.parse(inspect(...id));
    if (!data || !this.world) return false;
    const [x, y] = data.position as [number, number];
    this.zoom = Math.max(this.zoom, 4);
    this.aim(x, y);
    this.selection = id;
    this.removed = false;
    this.followPaused = false;
    this.list.hidden = true;
    this.redraw();
    return true;
  }

  reset() {
    this.selection = undefined;
    this.removed = false;
    this.list.hidden = true;
    this.zoom = 1;
    this.offset = [0, 0];
    this.detail.textContent = "マップの個体を選択してください。";
  }

  private pick(x: number, y: number) {
    const matches = this.hits.map(hit => ({ ...hit, distance: Math.hypot(hit.x - x, hit.y - y) }))
      .filter(hit => hit.distance <= hit.radius).sort((a, b) => a.distance - b.distance)
      // Issue #87: an individual near a seam is drawn twice; list it once.
      .filter((hit, k, all) => all.findIndex(o => o.id[0] === hit.id[0] && o.id[1] === hit.id[1]) === k);
    this.list.replaceChildren(...matches.map(hit =>
      new Option(species[hit.kind] + " " + hit.id.join(":"), hit.id.join(":"))));
    this.list.hidden = matches.length < 2;
    this.selection = matches[0]?.id;
    this.removed = false;
    this.followPaused = false;
    if (!this.selection) this.detail.textContent = "マップの個体を選択してください。";
    this.redraw();
  }

  draw(groups: Record<Kind, Sprite[]>, ids: Uint32Array,
    world: {width: number; height: number; land_columns: number; land_rows: number; wrap?: boolean},
    inspect: (index: number, generation: number) => string, shapes: number[][] = [],
    carcasses: number[][] = []) {
    const ctx = this.context;
    this.world = world;
    if (this.wrap !== Boolean(world.wrap)) {
      this.wrap = Boolean(world.wrap);
      this.clamp();
    }
    const { width, height } = this.canvas;
    // Look the selected individual up once per frame; the camera follows it when zoomed in.
    const data = this.selection && !this.removed ? JSON.parse(inspect(...this.selection)) : undefined;
    if (data && this.follow && !this.followPaused && this.zoom > 1) {
      const [x, y] = data.position as [number, number];
      this.aim(x, y);
    }
    const sx = width / world.width * this.zoom, sy = height / world.height * this.zoom;
    const [ox, oy] = this.offset;
    ctx.fillStyle = "#0c1b18";
    ctx.fillRect(0, 0, width, height);
    ctx.strokeStyle = "#213a32";
    ctx.beginPath();
    const cellW = width * this.zoom / world.land_columns, cellH = height * this.zoom / world.land_rows;
    // With wrap the grid repeats past the seams; otherwise only the world's own lines.
    const [c0, c1] = this.wrap ? [Math.floor(-ox / cellW), Math.ceil((width - ox) / cellW)] : [0, world.land_columns];
    const [r0, r1] = this.wrap ? [Math.floor(-oy / cellH), Math.ceil((height - oy) / cellH)] : [0, world.land_rows];
    for (let i = c0; i <= c1; i++) {
      const x = ox + i * cellW;
      if (x >= 0 && x <= width) { ctx.moveTo(x, 0); ctx.lineTo(x, height); }
    }
    for (let i = r0; i <= r1; i++) {
      const y = oy + i * cellH;
      if (y >= 0 && y <= height) { ctx.moveTo(0, y); ctx.lineTo(width, y); }
    }
    ctx.stroke();
    // Copies of the world to draw: itself, and with wrap the neighbours across each seam.
    const spanX = width * this.zoom, spanY = height * this.zoom;
    const copies = this.wrap
      ? [-1, 0, 1].flatMap(kx => [-1, 0, 1].map(ky => [kx * spanX, ky * spanY]))
      : [[0, 0]];
    // Issue #89: carcasses as small crosses in the dead animal's color (display only).
    const mark = Math.max(4, 3 * Math.min(sx, sy));
    ctx.lineWidth = 2;
    for (const [x, y, red, green, blue] of carcasses) {
      for (const [dx, dy] of copies) {
        const px = x * sx + ox + dx, py = y * sy + oy + dy;
        if (px < -mark || py < -mark || px > width + mark || py > height + mark) continue;
        ctx.strokeStyle = `rgb(${red},${green},${blue})`;
        ctx.beginPath();
        ctx.moveTo(px - mark, py - mark); ctx.lineTo(px + mark, py + mark);
        ctx.moveTo(px + mark, py - mark); ctx.lineTo(px - mark, py + mark);
        ctx.stroke();
      }
    }
    ctx.lineWidth = 1;
    this.hits = [];
    let cursor = 0, animal = 0;
    const population: Record<Kind, number[][]> = { plant: [], herbivore: [], carnivore: [] };
    let selectedTraits: number[] | undefined;
    for (const kind of ["plant", "herbivore", "carnivore"] as const) {
      for (const [x, y, r, state, red, green, blue] of groups[kind]) {
        const id: Id = [ids[cursor++], ids[cursor++]];
        const traits = kind === "plant" ? undefined : shapes[animal++];
        if (traits) population[kind].push(traits);
        if (this.selection && id[0] === this.selection[0] && id[1] === this.selection[1]) selectedTraits = traits;
        const size = Math.max(kind === "plant" ? 8 : 17, r * Math.min(sx, sy) * 2);
        for (const [dx, dy] of copies) {
          const px = x * sx + ox + dx, py = y * sy + oy + dy;
          if (px < -size || py < -size || px > width + size || py > height + size) continue;
          if (kind === "plant") drawPlantSprite(ctx, px, py, state, size, [red, green, blue]);
          else drawCreature(ctx, kind, px, py, size, [red, green, blue], creatureShape(kind, traits));
          this.hits.push({ id, kind, x: px, y: py, radius: Math.max(9, size / 2) });
        }
      }
    }
    if (!this.selection || this.removed) return;
    if (!data) {
      this.removed = true;
      this.detail.textContent = "個体 " + this.selection.join(":") + " は死亡または除去されました。";
      return;
    }
    const selected = this.hits.find(hit => hit.id[0] === this.selection![0] && hit.id[1] === this.selection![1]);
    if (selected) {
      ctx.strokeStyle = "#fce6a1";
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(selected.x, selected.y, selected.radius + 3, 0, 2 * Math.PI);
      ctx.stroke();
      ctx.lineWidth = 1;
    }
    this.show(data, selectedTraits, population[data.kind as Kind] ?? []);
  }

  private show(data: Record<string, unknown>, traits?: number[], population: number[][] = []) {
    const fmt = (value: unknown): string => value == null ? "未取得"
      : typeof value === "number" ? Number(value.toFixed(4)).toString()
      : typeof value === "boolean" ? value ? "はい" : "いいえ"
      : Array.isArray(value) ? value.map(fmt).join(" / ") : String(value);
    const labels: Record<string, string> = {
      position: "位置", rgb: "RGB（0〜1）", age: "年齢（Tick）", max_age: "寿命（Tick）",
      parent: "親ID", birth_tick: "出生Tick", hp: "HP", adult_hp_max: "成体HP上限",
      reserve_e: "予備E", reserve_e_max: "予備E上限", body_n: "身体N", reserve_n: "予備N",
      stomach_n: "胃N", stomach_n_max: "胃N上限", stomach_e: "胃E", stomach_e_max: "胃E上限",
      toxic: "有毒", toxin_type: "毒型", toxin_stock: "保有毒量", growth: "成長度",
      seed_cooldown: "種子クールダウン（Tick）", load: "被毒負荷（型順）",
      resistance: "毒耐性（型順）", feeding_active: "摂食制御が許可状態",
      target: "記録された対象ID", last_target: "直近の追跡対象ID",
      reproduction_cooldown: "繁殖クールダウン（Tick）", attack_cooldown: "攻撃クールダウン（Tick）",
      births: "直接出生数", well_fed_ticks: "満腹継続（Tick）", dose: "累積毒曝露",
      damage: "累積毒損傷（HP）", species: "種", tolerance: "現在のEでの色許容度",
      action: "実行した行動", reproduction: "実際の繁殖判定",
      diet: "食性の値（0＝草食〜1＝肉食）",
    };
    const kind = data.kind as Kind;
    const title = document.createElement("strong");
    // Issue #85: in the one-body world, name the diet level of the animal.
    const diet = typeof data.diet === "number" ? data.diet : undefined;
    const name = diet === undefined ? species[kind] : diet < 0.3 ? "草食" : diet < 0.7 ? "雑食" : "肉食";
    title.textContent = name + "  #" + (data.id as Id).join(":");
    const color = document.createElement("span");
    color.className = "swatch";
    color.style.backgroundColor = "rgb(" + (data.rgb as number[]).map(v => Math.round(v * 255)).join(",") + ")";
    title.prepend(color);
    const primary = kind === "plant" ? ["species", "age", "toxic", "growth", "body_n"]
      : ["species", "age", "hp", "reserve_e", "stomach_n"];
    const entries = (keys: string[]) => {
      const dl = document.createElement("dl");
      for (const key of keys) {
        const dt = document.createElement("dt"), dd = document.createElement("dd");
        dt.textContent = labels[key];
        dd.textContent = key === "toxin_type" && typeof data[key] === "number"
          ? (data[key] < 2 ? ["A", "B"][data[key]] : String(data[key])) : fmt(data[key]);
        dl.append(dt, dd);
      }
      return dl;
    };
    const play = document.body.dataset.mode !== "dev";
    // Rebuilt every frame: keep the open state here and toggle on pointerdown so a click
    // that spans two frames still opens it.
    const open = this.detailOpen ?? !play;
    const detail = document.createElement("details");
    detail.open = open;
    const summary = document.createElement("summary");
    summary.textContent = "詳しい状態";
    summary.onpointerdown = e => { if (e.button === 0) { this.detailOpen = !detail.open; detail.open = this.detailOpen; } };
    summary.onclick = e => { e.preventDefault(); if (e.detail === 0) { this.detailOpen = !detail.open; detail.open = this.detailOpen; } };
    if (play) {
      detail.append(summary, traitList(kind, data, traits, population));
    } else {
      const keys = Object.keys(labels).filter(k => !primary.includes(k) && (
        k in data || ["position", "rgb", "parent", "birth_tick"].includes(k)
        || kind !== "plant" && ["action", "reproduction"].includes(k)));
      detail.append(summary, entries(keys));
      if (kind !== "plant") {
        const memory = document.createElement("p");
        const values = data.memory as { rgb: number[]; risk_same_color: number }[] | null;
        memory.textContent = "学習した色と同色の危険度: " + (values == null ? "未取得" : values.length
          ? values.map(entry => fmt(entry.rgb) + " → " + fmt(entry.risk_same_color)).join("、") : "記憶なし");
        detail.append(memory);
      }
    }
    this.detail.replaceChildren(title, entries(primary), detail);
  }
}

type Level = [string, string, string];
const LEVELS: Record<string, Level> = {
  strong: ["強い", "普通", "弱い"], fast: ["速い", "普通", "遅い"], big: ["大きい", "普通", "小さい"],
};
/** Relative to the living individuals of the same kind: upper third / middle / lower third. */
function relative(value: number | undefined, column: number, population: number[][], words: Level): string {
  if (value == null || !Number.isFinite(value)) return "不明";
  const values = population.map(row => row[column]).filter(Number.isFinite).sort((a, b) => a - b);
  if (values.length < 3) return words[1];
  const low = values[Math.floor(values.length / 3)], high = values[Math.floor(values.length * 2 / 3)];
  return value > high ? words[0] : value < low ? words[2] : words[1];
}
function swatch(rgb: number[]) {
  const s = document.createElement("span");
  s.className = "swatch";
  s.style.backgroundColor = "rgb(" + rgb.map(v => Math.round(v * 255)).join(",") + ")";
  return s;
}

/** Play mode: only the traits that matter for toxin, color and learning (mimicry). */
function traitList(kind: Kind, data: Record<string, unknown>, traits: number[] | undefined,
  population: number[][]): HTMLElement {
  const dl = document.createElement("dl");
  dl.className = "trait-list";
  const add = (label: string, value: string | Node, hint?: string) => {
    const dt = document.createElement("dt"), dd = document.createElement("dd");
    dt.textContent = label;
    dd.append(value);
    if (hint) dd.title = hint;
    dl.append(dt, dd);
  };
  if (kind === "plant") {
    add("毒", data.toxic ? "あり" : "なし");
    return dl;
  }
  const others = kind === "herbivore" ? "草食" : "肉食";
  add("毒をつくる力", relative(traits?.[2], 2, population, LEVELS.strong), `ほかの${others}と比べた遺伝子の強さ`);
  const stock = (data.toxin_stock as number[] | null)?.reduce((a, b) => a + b, 0);
  add("いま持っている毒", stock == null ? "不明" : stock >= 0.5 ? "多い" : stock >= 0.05 ? "少し" : "ない",
    "食べた相手が受ける害は、この量で決まります");
  add("毒への耐性", relative(traits?.[3], 3, population, LEVELS.strong), `ほかの${others}と比べた強さ`);
  add("速さ", relative(traits?.[1], 1, population, LEVELS.fast), `ほかの${others}と比べた速さ`);
  if (kind === "herbivore") add("体の大きさ", relative(traits?.[0], 0, population, LEVELS.big), "体力（最大HP）の遺伝子");
  const memory = (data.memory as { rgb: number[]; harm: number }[] | null ?? [])
    .filter(m => m.harm > 0).sort((a, b) => b.harm - a.harm).slice(0, 4);
  const avoided = document.createElement("span");
  avoided.className = "avoided-colors";
  if (memory.length) avoided.append(...memory.map(m => swatch(m.rgb)));
  else avoided.textContent = "まだない";
  add(kind === "herbivore" ? "避けている植物の色" : "避けている獲物の色", avoided,
    "毒で害を受けた経験から覚えた色（記憶は遺伝しません）");
  return dl;
}
