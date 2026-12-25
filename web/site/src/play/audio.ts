import { type AudioSource, PULSE_SOURCE, TEST_PULSE } from "@v1z/ui";
import { Groove } from "../groove";
import { type Picture, readTags } from "./tags";

const FFT = 2048;
const CLEAN: MediaTrackConstraints = { echoCancellation: false, noiseSuppression: false, autoGainControl: false };
export const FILE_SOURCE = "file";
export const CHOOSE_FILES = "file:choose";
const GROOVE_SOURCE = "groove";
export const TAB_SOURCE = "tab";
const MIC_PREFIX = "mic:";

async function tagsOf(file: File) {
  try {
    const head = new Uint8Array(await file.slice(0, 12).arrayBuffer());
    const mp4 = new TextDecoder("latin1").decode(head.subarray(4, 8)) === "ftyp";
    return readTags(new Uint8Array(await (mp4 ? file : file.slice(0, TAG_BYTES)).arrayBuffer()));
  } catch (e) {
    console.warn(`audio: tags of ${file.name}: ${e}`);
    return {};
  }
}

function recording() {
  const session = (navigator as Navigator & { audioSession?: { type: string } }).audioSession;
  if (session) session.type = "play-and-record";
}

const TAG_BYTES = 4 << 20;

export interface Track {
  title: string;
  artist: string;
  album: string;
  picture?: Picture;
  file: string;
  tagged: boolean;
}

export class AudioInput {
  onChange?: () => void;
  onError?: (e: unknown) => void;
  source = PULSE_SOURCE;
  label = TEST_PULSE;
  track?: Track;
  private mics: AudioSource[] = [{ id: MIC_PREFIX, name: "Microphone" }];
  private ctx?: AudioContext;
  private analysers?: [AnalyserNode, AnalyserNode];
  private split?: ChannelSplitterNode;
  private buffer = new Float32Array(FFT);
  private groove = new Groove();
  private stream?: MediaStream;
  private node?: AudioNode;
  private player?: HTMLAudioElement;
  private files: File[] = [];
  private playing = 0;
  private url = "";
  private generation = 0;
  private wanted = "";
  private failures = 0;

  constructor() {
    navigator.mediaDevices?.addEventListener?.("devicechange", () => void this.listMics());
    void this.listMics();
  }

  get sources(): AudioSource[] {
    const media = navigator.mediaDevices as Partial<MediaDevices> | undefined;
    return [
      { id: PULSE_SOURCE, name: "Test pulse" },
      { id: GROOVE_SOURCE, name: "Demo beat" },
      ...(media?.getUserMedia ? this.mics : []),
      ...(media?.getDisplayMedia && !matchMedia("(pointer: coarse)").matches ? [{ id: TAB_SOURCE, name: "Tab or screen audio" }] : []),
      { id: FILE_SOURCE, name: this.files.length ? `Audio files (${this.files.length})` : "Audio files…" },
      ...(this.files.length ? [{ id: CHOOSE_FILES, name: "Choose other files…" }] : []),
    ];
  }

  get hasFiles() {
    return this.files.length > 0;
  }

  async select(id: string) {
    if (id === FILE_SOURCE) return this.play(this.files);
    const turn = this.begin(id);
    try {
      let name = TEST_PULSE;
      if (id === GROOVE_SOURCE) {
        await this.groove.start();
        if (!this.current(turn)) return;
        name = "Demo beat";
      } else if (id === TAB_SOURCE) {
        recording();
        const stream = await this.tab();
        if (!this.keep(turn, stream)) return;
        this.capture(stream);
        name = "Tab audio";
      } else if (id.startsWith(MIC_PREFIX)) {
        const deviceId = id.slice(MIC_PREFIX.length);
        recording();
        const stream = await navigator.mediaDevices.getUserMedia({ audio: { ...CLEAN, channelCount: 2, ...(deviceId ? { deviceId: { exact: deviceId } } : {}) } });
        if (!this.keep(turn, stream)) return;
        this.capture(stream);
        await this.listMics();
        if (!this.current(turn)) return;
        id = this.micId(stream) ?? id;
        name = this.mics.find((m) => m.id === id)?.name || stream.getAudioTracks()[0]?.label || "Microphone";
      } else if (id !== PULSE_SOURCE) throw new Error(`no audio source ${id}`);
      await this.ctx?.resume();
      if (this.current(turn)) this.set(id, name);
    } catch (e) {
      if (!this.current(turn)) return;
      this.release();
      this.set(PULSE_SOURCE, TEST_PULSE);
      throw e;
    }
  }

  async play(files: File[]) {
    if (!files.length) throw new Error("Pick some audio files first.");
    const audio = files.filter((f) => f.type.startsWith("audio/") || /\.(mp3|m4a|aac|wav|flac|ogg|opus)$/i.test(f.name));
    if (!audio.length) throw new Error("Those files aren't audio.");
    const turn = this.begin(FILE_SOURCE);
    this.files = audio;
    this.playing = 0;
    this.failures = 0;
    const ctx = this.context();
    const player = new Audio();
    player.addEventListener("ended", () => this.next(1));
    player.addEventListener("error", () => {
      if (this.player !== player) return;
      console.warn(`audio: can't play ${this.files[this.playing]?.name}`);
      if (++this.failures < this.files.length) return this.next(1);
      this.release();
      this.set(PULSE_SOURCE, TEST_PULSE);
      this.onError?.(new Error(this.files.length > 1 ? "This browser can't play any of those files." : "This browser can't play that file."));
    });
    player.addEventListener("playing", () => (this.failures = 0));
    this.player = player;
    this.node = ctx.createMediaElementSource(player);
    this.node.connect(ctx.destination);
    this.connect(this.node);
    void ctx.resume();
    if (this.current(turn)) this.load();
  }

  next(by: number) {
    if (!this.player || !this.files.length) return;
    this.playing = (this.playing + by + this.files.length) % this.files.length;
    this.load();
  }

  private begin(id: string) {
    const ended = this.track && id !== FILE_SOURCE;
    this.release();
    if (ended) this.onChange?.();
    this.wanted = id;
    return ++this.generation;
  }

  private current(turn: number) {
    if (turn === this.generation) return true;
    if (this.wanted !== GROOVE_SOURCE) this.groove.stop();
    return false;
  }

  private keep(turn: number, stream: MediaStream) {
    if (this.current(turn)) return true;
    for (const t of stream.getTracks()) t.stop();
    return false;
  }

  window(n: number): [Uint8Array, Uint8Array] | undefined {
    if (this.source === PULSE_SOURCE) return undefined;
    if (this.source === GROOVE_SOURCE) return this.groove.window(n);
    if (!this.analysers) return undefined;
    const [l, r] = this.analysers.map((a) => this.read(a, n));
    return [l, r];
  }

  private load() {
    const file = this.files[this.playing];
    URL.revokeObjectURL(this.url);
    this.url = URL.createObjectURL(file);
    this.player!.src = this.url;
    const key = `${file.name}:${file.size}:${file.lastModified}`;
    this.track = { title: file.name.replace(/\.[^.]+$/, ""), artist: "", album: "", file: key, tagged: false };
    void tagsOf(file).then((tags) => {
      if (this.track?.file !== key) return;
      this.track = { ...this.track, ...tags, title: tags.title ?? this.track.title, artist: tags.artist ?? "", album: tags.album ?? "", tagged: true };
      this.onChange?.();
    });
    this.set(FILE_SOURCE, file.name);
    void this.ctx?.resume();
    const player = this.player!;
    player.play().catch((e: unknown) => {
      if (!(e instanceof DOMException && e.name === "NotAllowedError")) return;
      this.onError?.(new Error("Click or tap the page to start the audio."));
      const stop = () => {
        removeEventListener("click", start);
        removeEventListener("keydown", start);
      };
      const start = () => {
        if (player !== this.player) return stop();
        void this.ctx?.resume();
        player.play().then(stop, () => {});
      };
      addEventListener("click", start);
      addEventListener("keydown", start);
    });
  }

  private read(a: AnalyserNode, n: number) {
    a.getFloatTimeDomainData(this.buffer);
    const out = new Uint8Array(n);
    const start = this.buffer.length - n;
    for (let i = 0; i < n; i++) out[i] = Math.round(Math.max(-1, Math.min(1, this.buffer[start + i])) * 127) & 0xff;
    return out;
  }

  private async tab() {
    const stream = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: { ...CLEAN, suppressLocalAudioPlayback: false } as MediaTrackConstraints });
    for (const t of stream.getVideoTracks()) t.stop();
    if (!stream.getAudioTracks().length) throw new Error("Nothing to hear: share a tab and turn on its audio.");
    return stream;
  }

  private capture(stream: MediaStream) {
    this.stream = stream;
    const ctx = this.context();
    this.node = ctx.createMediaStreamSource(stream);
    this.connect(this.node);
    for (const t of stream.getAudioTracks())
      t.addEventListener("ended", () => {
        if (this.stream === stream) void this.select(PULSE_SOURCE);
      });
  }

  private context() {
    if (!this.ctx) {
      const ctx = new AudioContext({ latencyHint: "interactive" });
      const split = ctx.createChannelSplitter(2);
      const analysers = [ctx.createAnalyser(), ctx.createAnalyser()] as [AnalyserNode, AnalyserNode];
      analysers.forEach((a, i) => {
        a.fftSize = FFT;
        split.connect(a, i);
      });
      this.ctx = ctx;
      this.analysers = analysers;
      this.split = split;
    }
    return this.ctx;
  }

  private connect(node: AudioNode) {
    const up = this.ctx!.createGain();
    up.channelCount = 2;
    up.channelCountMode = "explicit";
    up.channelInterpretation = "speakers";
    node.connect(up).connect(this.split!);
  }

  private release() {
    this.groove.stop();
    for (const t of this.stream?.getTracks() ?? []) t.stop();
    this.stream = undefined;
    this.node?.disconnect();
    this.node = undefined;
    this.player?.pause();
    this.player = undefined;
    this.track = undefined;
  }

  private set(source: string, label: string) {
    this.source = source;
    this.label = source === PULSE_SOURCE ? TEST_PULSE : label;
    this.onChange?.();
  }

  private micId(stream: MediaStream) {
    const deviceId = stream.getAudioTracks()[0]?.getSettings().deviceId;
    return deviceId && this.mics.some((m) => m.id === MIC_PREFIX + deviceId) ? MIC_PREFIX + deviceId : undefined;
  }

  private async listMics() {
    const devices = (await navigator.mediaDevices?.enumerateDevices?.().catch(() => [])) ?? [];
    const inputs = devices.filter((d) => d.kind === "audioinput" && d.deviceId && d.label);
    const mics = inputs.length ? inputs.map((d) => ({ id: MIC_PREFIX + d.deviceId, name: d.label.replace(/\s*\([0-9a-f]{4}:[0-9a-f]{4}\)$/i, "") })) : [{ id: MIC_PREFIX, name: "Microphone" }];
    if (JSON.stringify(mics) === JSON.stringify(this.mics)) return;
    this.mics = mics;
    this.onChange?.();
  }
}
