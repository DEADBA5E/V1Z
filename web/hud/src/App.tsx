import { For, Show, createEffect, createSignal, onCleanup, onMount } from "solid-js";
import type { Telemetry } from "./gen/protocol";
import { HudMode, Level } from "./gen/protocol";
import { type Connection, connect, spectrum, waveform } from "./socket";

const display = new URLSearchParams(location.search).get("view") === "display";

export function App() {
  const conn = connect(display ? { rate: 60, points: 512 } : { rate: 30, points: 256 });
  document.documentElement.classList.toggle("display", display);
  const mode = () => (display ? conn.state.mode : HudMode.Full);
  return (
    <div class="hud" data-mode={mode()}>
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
  return (
    <aside class="panel">
      <header>
        <h1>V1Z</h1>
        <span class="dot" classList={{ on: connected() }} title={connected() ? "connected" : "disconnected"} />
        <Show when={display}>
          <span class="host">{state.host}</span>
        </Show>
      </header>
      <section class="now">
        <div class="label">{state.engine || "—"}</div>
        <div class="preset">{state.preset || state.scene || "—"}</div>
        <div class="sub">
          {state.output}
          <Show when={state.audio}> · {state.audio}</Show>
        </div>
      </section>
      <Stats t={t()} />
      <Scope conn={props.conn} />
      <section class="controls">
        <button onClick={() => send({ action: "preset.next" })}>Next</button>
        <button onClick={() => send({ action: "preset.random" })}>Random</button>
        <button classList={{ active: state.auto_switch }} onClick={() => send({ action: "preset.auto", value: !state.auto_switch })}>
          Auto{state.auto_switch && state.switch_seconds ? ` ${Math.round(state.switch_seconds)}s` : ""}
        </button>
      </section>
      <section class="controls modes">
        <For each={[HudMode.Full, HudMode.Compact, HudMode.Hidden]}>
          {(m) => (
            <button classList={{ active: state.mode === m }} onClick={() => send({ action: "hud.mode", value: m })}>
              {m}
            </button>
          )}
        </For>
      </section>
      <Logs conn={props.conn} />
      <Show when={display}>
        <footer>
          <Join url={state.url} />
        </footer>
      </Show>
    </aside>
  );
}

function Stats(props: { t?: Telemetry }) {
  const n = (v: number | undefined, d = 1) => (v === undefined ? "—" : v.toFixed(d));
  return (
    <section class="stats">
      <div>
        <b>{n(props.t?.fps)}</b>
        <span>fps</span>
      </div>
      <div>
        <b>{n(props.t?.cpu_ms, 2)}</b>
        <span>cpu ms</span>
      </div>
      <div>
        <b>{n(props.t?.gpu_ms, 2)}</b>
        <span>gpu ms</span>
      </div>
      <div>
        <b>{props.t?.missed ?? "—"}</b>
        <span>missed</span>
      </div>
      <Meter label="bass" v={props.t?.bass} />
      <Meter label="mid" v={props.t?.mid} />
      <Meter label="treb" v={props.t?.treb} />
    </section>
  );
}

function Meter(props: { label: string; v?: number }) {
  return (
    <div class="meter">
      <i style={{ width: `${Math.min(100, ((props.v ?? 0) / 2) * 100)}%` }} />
      <span>{props.label}</span>
    </div>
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
      ctx.fillStyle = "rgba(120, 180, 255, 0.35)";
      spec.forEach((v, i) => {
        const bh = (v / 255) * h;
        ctx.fillRect(i * bw, h - bh, Math.max(1, bw - dpr), bh);
      });
      const wave = waveform(t);
      ctx.strokeStyle = "rgba(255, 255, 255, 0.9)";
      ctx.lineWidth = 1.5 * dpr;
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
  createEffect(() => {
    props.conn.logs();
    if (stick) queueMicrotask(() => (box.scrollTop = box.scrollHeight));
  });
  const fmt = (s: number) => {
    const m = Math.floor(s / 60);
    return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  };
  return (
    <div class="logs" ref={box} onScroll={() => (stick = box.scrollTop + box.clientHeight >= box.scrollHeight - 8)}>
      <For each={props.conn.logs()}>
        {(l) => (
          <div class={`line ${l.level}`}>
            <time>{fmt(l.time)}</time>
            <span class="src">{l.source}</span>
            <span class="text">{l.text}</span>
          </div>
        )}
      </For>
    </div>
  );
}

function Strip(props: { conn: Connection }) {
  const t = useTelemetry(props.conn);
  const last = () => props.conn.logs().at(-1);
  return (
    <div class="strip">
      <b>V1Z</b>
      <span class="preset">{props.conn.state.preset || props.conn.state.scene}</span>
      <span>{t()?.fps.toFixed(0) ?? "—"} fps</span>
      <Meter label="bass" v={t()?.bass} />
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
