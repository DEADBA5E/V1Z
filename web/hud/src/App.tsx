import { For, Show, createEffect, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import type { Action, Deck, NowPlaying, Telemetry } from "./gen/protocol";
import { ArtEffect, HudMode, Level } from "./gen/protocol";
import { type Connection, connect, spectrum, waveform } from "./socket";
import { onAudio, startViz, vizAudio, vizOutput, vizStatus, vizWarp } from "./viz";

const view = new URLSearchParams(location.search).get("view");
const viz = view === "viz" || location.pathname === "/viz";
const display = viz || view === "display";
const BUDGET_MS = 1000 / 60;

export function App() {
  const conn = viz ? connect(null, onAudio) : connect(display ? { rate: 60, points: 256 } : { rate: 30, points: 128 });
  document.documentElement.classList.toggle("display", display);
  document.documentElement.classList.toggle("viz", viz);
  const mode = () => (display ? conn.state.mode : HudMode.Full);
  return (
    <>
      <Show when={viz}>
        <Canvas conn={conn} />
      </Show>
      <div class="hud" data-mode={mode()} style={{ opacity: display ? conn.state.hud_opacity || 1 : 1 }}>
        <Show when={mode() === HudMode.Full}>
          <Panel conn={conn} />
        </Show>
        <Show when={mode() === HudMode.Compact}>
          <Strip conn={conn} />
        </Show>
        <Show when={mode() === HudMode.Hidden}>
          <div class="corner">
            <Join url={conn.state.url} />
          </div>
        </Show>
      </div>
    </>
  );
}

const MODES = [HudMode.Full, HudMode.Compact, HudMode.Hidden];

function Canvas(props: { conn: Connection }) {
  let canvas!: HTMLCanvasElement;
  const [error, setError] = createSignal("");
  const { state, send } = props.conn;
  const keys: Record<string, () => void> = {
    h: () => send({ action: "hud.mode", value: MODES[(MODES.indexOf(state.mode) + 1) % MODES.length] }),
    n: () => send({ action: "preset.next" }),
    r: () => send({ action: "preset.random" }),
    a: () => send({ action: "art.next" }),
    f: () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()),
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey || e.target instanceof HTMLInputElement) return;
    keys[e.key.toLowerCase()]?.();
  };
  onMount(() => {
    window.addEventListener("keydown", onKey);
    startViz(canvas, props.conn).catch((e) => setError(String(e?.message ?? e)));
  });
  onCleanup(() => window.removeEventListener("keydown", onKey));
  return (
    <>
      <canvas class="viz" ref={canvas} onDblClick={() => keys.f()} />
      <Show when={error() || vizStatus()}>
        <div class="viz-status" classList={{ bad: !!error() }}>
          {error() || vizStatus()}
        </div>
      </Show>
    </>
  );
}

function useTelemetry(conn: Connection) {
  const [t, setT] = createSignal<Telemetry | undefined>(conn.latest());
  let raf = 0;
  const off = conn.onTelemetry((v) => {
    if (raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      setT(v);
    });
  });
  onCleanup(() => {
    off();
    cancelAnimationFrame(raf);
  });
  return t;
}

function Panel(props: { conn: Connection }) {
  const { state, connected, send } = props.conn;
  const t = useTelemetry(props.conn);
  const warpSource = () => (viz ? vizWarp() : state.art_warp_source);
  return (
    <aside class="panel">
      <header>
        <h1>V1Z</h1>
        <span class="dot" classList={{ on: connected() }} />
        <span class="engine">{viz ? `${state.engine || "MilkDrop 2.25c"} · WebGPU` : state.engine}</span>
        <Show when={display}>
          <span class="host">{state.host}</span>
        </Show>
      </header>
      <Show when={state.link}>
        <Playing conn={props.conn} />
      </Show>
      <Stats t={t()} output={viz ? vizOutput() : state.output} />
      <div class="row audio">
        <Bar label="B" v={(t()?.bass ?? 0) / 2} />
        <Bar label="M" v={(t()?.mid ?? 0) / 2} />
        <Bar label="T" v={(t()?.treb ?? 0) / 2} />
        <Scope conn={props.conn} />
        <span class="tag">{viz ? vizAudio() : state.audio}</span>
      </div>
      <div class="row named">
        <button onClick={() => send({ action: "preset.next" })}>Next</button>
        <button onClick={() => send({ action: "preset.random" })}>Random</button>
        <button classList={{ active: state.auto_switch }} onClick={() => send({ action: "preset.auto", value: !state.auto_switch })}>
          Auto{state.auto_switch && state.switch_seconds ? ` ${Math.round(state.switch_seconds)}s` : ""}
        </button>
        <span class="name" title={state.preset}>
          {state.preset || "—"}
        </span>
      </div>
      <div class="row named">
        <button onClick={() => send({ action: "art.next" })}>Art</button>
        <button classList={{ active: state.art }} onClick={() => send({ action: "art.enabled", value: !state.art })}>
          {state.art ? "On" : "Off"}
        </button>
        <Show when={state.link}>
          <button classList={{ active: state.art_follow }} title="show the cover of what the DJ is playing" onClick={() => send({ action: "art.follow", value: !state.art_follow })}>
            Follow
          </button>
        </Show>
        <select value={state.art_effect} onChange={(e) => send({ action: "art.effect", value: e.currentTarget.value as ArtEffect })}>
          <For each={Object.values(ArtEffect)}>{(fx) => <option value={fx}>{fx}</option>}</For>
        </select>
        <span class="name" title={state.art_image}>
          {state.art_image || "no artwork"}
        </span>
        <Show when={warpSource()}>
          <span class="tag warp" classList={{ fallback: warpSource() === "fallback" }} title="what drives the artwork warp">
            warp: {warpSource()}
          </span>
        </Show>
      </div>
      <Show when={state.web_layers > 0}>
        <div class="row named">
          <button classList={{ active: state.web }} title="web pages drawn over the visuals" onClick={() => send({ action: "web.enabled", value: !state.web })}>
            Web {state.web ? "On" : "Off"}
          </button>
          <span class="name">
            {state.web_layers} web {state.web_layers === 1 ? "layer" : "layers"}
          </span>
        </div>
      </Show>
      <div class="faders">
        <Fader label="Viz" value={state.viz_opacity} send={(v) => send({ action: "viz.opacity", value: v })} />
        <Fader label="Art" value={state.art_opacity} send={(v) => send({ action: "art.opacity", value: v })} />
        <Fader label="Warp" value={state.art_warp} send={(v) => send({ action: "art.warp", value: v })} />
        <Fader label="Grade" value={state.art_grade} send={(v) => send({ action: "art.grade", value: v })} />
        <Fader label="HUD opacity" value={state.hud_opacity} min={0.1} send={(v) => send({ action: "hud.opacity", value: v })} />
      </div>
      <Logs conn={props.conn} />
      <footer>
        <Modes mode={state.mode} send={send} />
        <Show when={display}>
          <Join url={state.url} />
        </Show>
      </footer>
    </aside>
  );
}

export function cover(hash: string) {
  return hash ? `/art/now/${hash}` : "";
}

function bpm(v: number) {
  return v > 0 ? v.toFixed(1) : "—";
}

function Playing(props: { conn: Connection }) {
  const { state } = props.conn;
  const others = () => state.decks.filter((d) => d.player !== state.focus);
  return (
    <section class="playing">
      <Show when={state.now.title || state.now.artist} fallback={<Idle link={state.link} decks={state.decks.length} />}>
        <Now now={state.now} />
      </Show>
      <Show when={others().length}>
        <div class="decks">
          <For each={others()}>{(d) => <DeckChip deck={d} />}</For>
        </div>
      </Show>
    </section>
  );
}

function Idle(props: { link: string; decks: number }) {
  return (
    <div class="now idle">
      <span class="tag">{props.decks ? "no track on air" : "no decks"} · {props.link}</span>
    </div>
  );
}

function Now(props: { now: NowPlaying }) {
  return (
    <div class="now">
      <Show when={props.now.art} fallback={<div class="cover blank">{props.now.player || ""}</div>}>
        <img class="cover" src={cover(props.now.art)} alt="" />
      </Show>
      <div class="meta">
        <span class="title" title={props.now.title}>
          {props.now.title || "untitled"}
        </span>
        <span class="artist" title={props.now.artist}>
          {props.now.artist}
        </span>
        <Show when={props.now.album}>
          <span class="album">{props.now.album}</span>
        </Show>
      </div>
      <div class="tempo">
        <b>{bpm(props.now.bpm)}</b>
        <span class="tag">
          BPM{props.now.key ? ` · ${props.now.key}` : ""} · deck {props.now.player}
        </span>
      </div>
    </div>
  );
}

function DeckChip(props: { deck: Deck }) {
  const d = () => props.deck;
  return (
    <div class="deck" classList={{ playing: d().playing, air: d().on_air }}>
      <span class="num">{d().player}</span>
      <span class="flags">
        <i classList={{ on: d().playing }} title="playing">
          ▶
        </i>
        <i classList={{ on: d().on_air }} title="on air">
          AIR
        </i>
        <i classList={{ on: d().master }} title="tempo master">
          M
        </i>
      </span>
      <span class="name" title={`${d().title} — ${d().artist}`}>
        {d().title || "—"}
        <Show when={d().artist}>
          <span class="tag"> · {d().artist}</span>
        </Show>
      </span>
      <span class="bpm">{bpm(d().bpm)}</span>
    </div>
  );
}

function Modes(props: { mode: HudMode; send: (a: Action) => void }) {
  return (
    <div class="row modes">
      <For each={[HudMode.Full, HudMode.Compact, HudMode.Hidden]}>
        {(m) => (
          <button classList={{ active: props.mode === m }} onClick={() => props.send({ action: "hud.mode", value: m })}>
            {m}
          </button>
        )}
      </For>
    </div>
  );
}

function missedPerMinute() {
  const history: [number, number][] = [];
  return (t?: Telemetry) => {
    if (!t) return 0;
    const now = performance.now();
    history.push([now, t.missed]);
    while (history.length > 1 && now - history[0][0] > 60_000) history.shift();
    return Math.max(0, t.missed - history[0][1]);
  };
}

function Stats(props: { t?: Telemetry; output: string }) {
  const n = (v: number | undefined, d = 1) => (v === undefined ? "—" : v.toFixed(d));
  const rate = missedPerMinute();
  const missed = createMemo(() => rate(props.t));
  return (
    <div class="stats">
      <span class="res">{props.output.split(" · ")[0] || "—"}</span>
      <Meter label="fps" text={n(props.t?.fps, 0)} v={(props.t?.fps ?? 0) / 60} />
      <Meter label="cpu" text={n(props.t?.cpu_ms)} v={(props.t?.cpu_ms ?? 0) / BUDGET_MS} warn />
      <Meter label="gpu" text={n(props.t?.gpu_ms)} v={(props.t?.gpu_ms ?? 0) / BUDGET_MS} warn />
      <span class="missed" classList={{ bad: missed() > 0 }} title="missed vblanks in the last minute">
        <span class="label">miss/min</span> <b>{missed()}</b>
      </span>
    </div>
  );
}

function Meter(props: { label: string; text: string; v: number; warn?: boolean }) {
  const v = () => Math.max(0, Math.min(1, props.v));
  return (
    <span class="meter" classList={{ hot: !!props.warn && v() > 0.8 }}>
      <span class="label">{props.label}</span>
      <i>
        <b style={{ width: `${v() * 100}%` }} />
      </i>
      <span class="val">{props.text}</span>
    </span>
  );
}

function Bar(props: { label: string; v: number }) {
  return (
    <span class="bar">
      <i style={{ height: `${Math.max(0, Math.min(1, props.v)) * 100}%` }} />
      <span>{props.label}</span>
    </span>
  );
}

function Fader(props: { label: string; value: number; min?: number; send: (v: number) => void }) {
  const [local, setLocal] = createSignal<number | undefined>();
  let pending: number | undefined;
  let raf = 0;
  const push = (v: number) => {
    setLocal(v);
    pending = v;
    if (!raf)
      raf = requestAnimationFrame(() => {
        raf = 0;
        if (pending !== undefined) props.send(pending);
      });
  };
  const value = () => local() ?? props.value;
  return (
    <label class="fader">
      <span class="label">{props.label}</span>
      <input
        type="range"
        min={props.min ?? 0}
        max={1}
        step={0.01}
        value={value()}
        style={{ "--pct": `${((value() - (props.min ?? 0)) / (1 - (props.min ?? 0))) * 100}%` }}
        onInput={(e) => push(+e.currentTarget.value)}
        onChange={() => setLocal(undefined)}
      />
      <span class="val">{Math.round(value() * 100)}</span>
    </label>
  );
}

function Scope(props: { conn: Connection }) {
  let canvas!: HTMLCanvasElement;
  onMount(() => {
    const ctx = canvas.getContext("2d")!;
    let pending: Telemetry | undefined;
    let raf = 0;
    const draw = () => {
      raf = 0;
      const t = pending;
      if (!t) return;
      const dpr = window.devicePixelRatio || 1;
      const w = canvas.clientWidth * dpr;
      const h = canvas.clientHeight * dpr;
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
      ctx.clearRect(0, 0, w, h);
      const spec = spectrum(t);
      const bw = w / Math.max(1, spec.length);
      ctx.fillStyle = "rgba(120, 180, 255, 0.45)";
      spec.forEach((v, i) => {
        const bh = (v / 255) * h;
        ctx.fillRect(i * bw, h - bh, Math.max(1, bw - 0.5), bh);
      });
      const wave = waveform(t);
      ctx.strokeStyle = "rgba(255, 255, 255, 0.9)";
      ctx.lineWidth = dpr;
      ctx.beginPath();
      wave.forEach((v, i) => {
        const x = (i / Math.max(1, wave.length - 1)) * w;
        const y = h / 2 - (v / 128) * (h / 2);
        if (i) ctx.lineTo(x, y);
        else ctx.moveTo(x, y);
      });
      ctx.stroke();
    };
    const off = props.conn.onTelemetry((t) => {
      pending = t;
      if (!raf) raf = requestAnimationFrame(draw);
    });
    onCleanup(() => {
      off();
      cancelAnimationFrame(raf);
    });
  });
  return <canvas class="scope" ref={canvas} />;
}

function Logs(props: { conn: Connection }) {
  let box!: HTMLDivElement;
  let stick = true;
  const [open, setOpen] = createSignal(localStorage.getItem(`logs-open-${display}`) === "1");
  const toggle = () => {
    setOpen(!open());
    try {
      localStorage.setItem(`logs-open-${display}`, open() ? "1" : "0");
    } catch {}
    stick = true;
    queueMicrotask(() => (box.scrollTop = box.scrollHeight));
  };
  createEffect(() => {
    props.conn.logs();
    open();
    if (stick) queueMicrotask(() => (box.scrollTop = box.scrollHeight));
  });
  const fmt = (s: number) => {
    const m = Math.floor(s / 60);
    return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  };
  return (
    <section class="logbox" classList={{ open: open() }}>
      <header class="loghead" onClick={toggle}>
        <span>Log</span>
        <span class="count">{props.conn.logs().length}</span>
        <button class="toggle">{open() ? "Collapse" : "Expand"}</button>
      </header>
    <div class="logs" ref={box} onScroll={() => (stick = box.scrollTop + box.clientHeight >= box.scrollHeight - 8)}>
      <For each={props.conn.logs()}>
        {(l) => (
          <div class={`line ${l.level}`}>
            <time>{fmt(l.time)}</time>
            <time class="short">{fmt(l.time).slice(3)}</time>
            <span class="src">{l.source}</span>
            <span class="text">{l.text}</span>
          </div>
        )}
      </For>
    </div>
    </section>
  );
}

function Strip(props: { conn: Connection }) {
  const t = useTelemetry(props.conn);
  const last = () => props.conn.logs().at(-1);
  return (
    <div class="strip">
      <b>V1Z</b>
      <Show when={props.conn.state.now.title} fallback={<span class="name">{props.conn.state.preset || props.conn.state.scene}</span>}>
        <span class="name">
          {props.conn.state.now.title}
          <Show when={props.conn.state.now.artist}>
            <span class="tag"> · {props.conn.state.now.artist}</span>
          </Show>
        </span>
        <span class="tag">{bpm(props.conn.state.now.bpm)} BPM</span>
      </Show>
      <Meter label="fps" text={t()?.fps.toFixed(0) ?? "—"} v={(t()?.fps ?? 0) / 60} />
      <Show when={last()}>{(l) => <span class={`text ${l().level === Level.Info ? "" : l().level}`}>{l().text}</span>}</Show>
    </div>
  );
}

function Join(props: { url: string }) {
  return (
    <div class="join">
      <img class="qr" src="/api/qr.svg" alt="" />
      <span>{props.url.replace(/\/$/, "")}</span>
    </div>
  );
}
