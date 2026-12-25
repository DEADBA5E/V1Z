import { type Controller, type Hud, type HudState, type Library, loadLibrary, type PresetPicker, type Shape } from "@v1z/ui";
import { createEffect, createResource, onCleanup } from "solid-js";
import type { Connection } from "./socket";

const KEYS: (keyof HudState)[] = ["art", "art_effect", "art_grade", "art_opacity", "art_palette", "art_warp", "preset", "viz_opacity", "web", "web_layers"];

declare module "solid-js" {
  namespace JSX {
    interface IntrinsicElements {
      "v1z-hud": HTMLAttributes<Hud> & { hide?: string; shape?: Shape };
      "v1z-picker": HTMLAttributes<PresetPicker>;
    }
  }
}

export function hubController(conn: Connection): Controller {
  const listeners = new Set<() => void>();
  createEffect(() => {
    for (const k of KEYS) void conn.state[k];
    for (const p of conn.state.palettes) void [p.name, p.colors.length];
    for (const l of listeners) l();
  });
  return {
    get state() {
      return conn.state;
    },
    send: conn.send,
    subscribe(l) {
      listeners.add(l);
      return () => void listeners.delete(l);
    },
  };
}

export function SharedHud(props: { conn: Connection; shape: Shape; class?: string; picker?: boolean }) {
  const controller = hubController(props.conn);
  const [library] = createResource<Library | undefined>(() => (props.picker ? loadLibrary(undefined, new URLSearchParams(location.search).has("all")).catch(() => undefined) : Promise.resolve(undefined)));
  let picker: PresetPicker | undefined;
  let hud!: Hud;
  createEffect(() => {
    const lib = library();
    if (picker && lib) {
      picker.library = lib;
      hud.picker = picker;
    }
  });
  const pick = () => {
    if (matchMedia("(max-width: 720px)").matches) picker?.close();
  };
  onCleanup(() => picker?.removeEventListener("pick", pick));
  return (
    <>
      <v1z-hud
        class={props.class}
        shape={props.shape}
        ref={(el) => {
          hud = el;
          el.controller = controller;
        }}
      />
      {props.picker && (
        <v1z-picker
          ref={(el) => {
            picker = el;
            el.addEventListener("pick", pick);
          }}
        />
      )}
    </>
  );
}
