const BPM = 124;
const STEP = 60 / BPM / 4;
const LOOKAHEAD = 0.12;
const BASS = [0, 0, 12, 0, 0, 12, 0, 7, 0, 0, 12, 0, 3, 0, 12, 5];
const ROOT = 43.65;

export class Groove {
  private ctx?: AudioContext;
  private analyser?: AnalyserNode;
  private out?: GainNode;
  private noise?: AudioBuffer;
  private buffer = new Float32Array(1024);
  private step = 0;
  private next = 0;
  private timer = 0;

  get playing(): boolean {
    return !!this.timer;
  }

  async start() {
    if (!this.ctx) {
      const session = (navigator as Navigator & { audioSession?: { type: string } }).audioSession;
      if (session) session.type = "playback";
      const ctx = new AudioContext({ latencyHint: "playback" });
      this.ctx = ctx;
      this.out = ctx.createGain();
      this.out.gain.value = 0.8;
      this.analyser = ctx.createAnalyser();
      this.analyser.fftSize = 1024;
      this.out.connect(this.analyser);
      this.analyser.connect(ctx.destination);
      this.noise = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate);
      const d = this.noise.getChannelData(0);
      for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    }
    const resumed = this.ctx.resume();
    const unlock = this.ctx.createBufferSource();
    unlock.buffer = this.ctx.createBuffer(1, 1, this.ctx.sampleRate);
    unlock.connect(this.ctx.destination);
    unlock.start();
    await resumed;
    this.next = this.ctx.currentTime + 0.05;
    this.step = 0;
    this.timer = window.setInterval(() => this.schedule(), 25);
  }

  stop() {
    clearInterval(this.timer);
    this.timer = 0;
    void this.ctx?.suspend();
  }

  window(n: number): [Uint8Array, Uint8Array] | undefined {
    if (!this.analyser || !this.playing) return undefined;
    this.analyser.getFloatTimeDomainData(this.buffer);
    const w = new Uint8Array(n);
    const start = this.buffer.length - n;
    for (let i = 0; i < n; i++) w[i] = Math.round(Math.max(-1, Math.min(1, this.buffer[start + i])) * 127) & 0xff;
    return [w, w];
  }

  private schedule() {
    const ctx = this.ctx!;
    while (this.next < ctx.currentTime + LOOKAHEAD) {
      const s = this.step % 16;
      const bar = Math.floor(this.step / 16) % 8;
      if (s % 4 === 0) this.kick(this.next);
      if (s % 4 === 2) this.hat(this.next, 0.32, 0.05);
      else if (bar >= 2) this.hat(this.next, 0.08, 0.02);
      if (bar >= 4 && (s === 4 || s === 12)) this.clap(this.next);
      if (bar >= 1) this.bass(this.next, ROOT * 2 ** (BASS[s] / 12), s % 2 ? 0.18 : 0.28);
      this.next += STEP;
      this.step++;
    }
  }

  private env(t: number, peak: number, decay: number): GainNode {
    const g = this.ctx!.createGain();
    g.gain.setValueAtTime(peak, t);
    g.gain.exponentialRampToValueAtTime(0.0001, t + decay);
    g.connect(this.out!);
    return g;
  }

  private kick(t: number) {
    const o = this.ctx!.createOscillator();
    o.frequency.setValueAtTime(150, t);
    o.frequency.exponentialRampToValueAtTime(42, t + 0.12);
    o.connect(this.env(t, 1, 0.42));
    o.start(t);
    o.stop(t + 0.45);
  }

  private hat(t: number, level: number, decay: number) {
    const src = this.ctx!.createBufferSource();
    src.buffer = this.noise!;
    const hp = this.ctx!.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = 8000;
    src.connect(hp).connect(this.env(t, level, decay));
    src.start(t, Math.random() * 0.5, decay + 0.02);
  }

  private clap(t: number) {
    const src = this.ctx!.createBufferSource();
    src.buffer = this.noise!;
    const bp = this.ctx!.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.value = 1500;
    bp.Q.value = 0.8;
    src.connect(bp).connect(this.env(t, 0.5, 0.18));
    src.start(t, Math.random() * 0.5, 0.2);
  }

  private bass(t: number, freq: number, level: number) {
    const o = this.ctx!.createOscillator();
    o.type = "sawtooth";
    o.frequency.value = freq;
    const lp = this.ctx!.createBiquadFilter();
    lp.type = "lowpass";
    lp.Q.value = 9;
    lp.frequency.setValueAtTime(1800, t);
    lp.frequency.exponentialRampToValueAtTime(140, t + 0.14);
    o.connect(lp).connect(this.env(t, level, 0.16));
    o.start(t);
    o.stop(t + 0.18);
  }
}
