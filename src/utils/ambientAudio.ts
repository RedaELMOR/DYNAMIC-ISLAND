export type AmbientMode = "off" | "rain" | "brown" | "lofi" | "drone";

class AmbientAudioEngine {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private activeNodes: AudioNode[] = [];
  private mode: AmbientMode = "off";
  private volume = 0.35;

  private ensureContext(): AudioContext {
    if (!this.ctx) {
      this.ctx = new AudioContext();
      this.masterGain = this.ctx.createGain();
      this.masterGain.gain.value = this.volume;
      this.masterGain.connect(this.ctx.destination);
    }
    if (this.ctx.state === "suspended") {
      this.ctx.resume().catch(() => {});
    }
    return this.ctx;
  }

  private createNoiseBuffer(ctx: AudioContext, kind: "white" | "brown" | "crackle"): AudioBuffer {
    const length = ctx.sampleRate * 3;
    const buffer = ctx.createBuffer(1, length, ctx.sampleRate);
    const out = buffer.getChannelData(0);

    if (kind === "white") {
      for (let i = 0; i < length; i++) {
        out[i] = Math.random() * 2 - 1;
      }
    } else if (kind === "brown") {
      let last = 0;
      for (let i = 0; i < length; i++) {
        const white = Math.random() * 2 - 1;
        last = (last + 0.02 * white) / 1.02;
        out[i] = Math.max(-1, Math.min(1, last * 3.4));
      }
    } else {
      let last = 0;
      for (let i = 0; i < length; i++) {
        const white = Math.random() * 2 - 1;
        last = (last + 0.015 * white) / 1.015;
        const pop = Math.random() < 0.0014 ? (Math.random() * 2 - 1) * 0.75 : 0;
        out[i] = Math.max(-1, Math.min(1, last * 1.4 + pop));
      }
    }
    return buffer;
  }

  private clearNodes() {
    for (const node of this.activeNodes) {
      try {
        if ("stop" in node && typeof (node as AudioScheduledSourceNode).stop === "function") {
          (node as AudioScheduledSourceNode).stop();
        }
        node.disconnect();
      } catch {
        // Ignore already-stopped nodes
      }
    }
    this.activeNodes = [];
  }

  public setMode(next: AmbientMode) {
    if (this.mode === next) return;
    this.mode = next;
    this.clearNodes();

    if (next === "off") return;

    const ctx = this.ensureContext();
    const out = this.masterGain!;

    if (next === "rain") {
      const src = ctx.createBufferSource();
      src.buffer = this.createNoiseBuffer(ctx, "white");
      src.loop = true;

      const bandpass = ctx.createBiquadFilter();
      bandpass.type = "bandpass";
      bandpass.frequency.value = 1150;
      bandpass.Q.value = 0.55;

      const lowshelf = ctx.createBiquadFilter();
      lowshelf.type = "lowshelf";
      lowshelf.frequency.value = 280;
      lowshelf.gain.value = 5;

      src.connect(bandpass);
      bandpass.connect(lowshelf);
      lowshelf.connect(out);
      src.start();
      this.activeNodes.push(src, bandpass, lowshelf);
    } else if (next === "brown") {
      const src = ctx.createBufferSource();
      src.buffer = this.createNoiseBuffer(ctx, "brown");
      src.loop = true;

      const lp = ctx.createBiquadFilter();
      lp.type = "lowpass";
      lp.frequency.value = 420;

      src.connect(lp);
      lp.connect(out);
      src.start();
      this.activeNodes.push(src, lp);
    } else if (next === "lofi") {
      const src = ctx.createBufferSource();
      src.buffer = this.createNoiseBuffer(ctx, "crackle");
      src.loop = true;

      const hp = ctx.createBiquadFilter();
      hp.type = "highpass";
      hp.frequency.value = 340;

      const lp = ctx.createBiquadFilter();
      lp.type = "lowpass";
      lp.frequency.value = 4800;

      src.connect(hp);
      hp.connect(lp);
      lp.connect(out);
      src.start();
      this.activeNodes.push(src, hp, lp);
    } else if (next === "drone") {
      const freqs = [110, 164.81, 220];
      const lp = ctx.createBiquadFilter();
      lp.type = "lowpass";
      lp.frequency.value = 360;
      lp.connect(out);
      this.activeNodes.push(lp);

      for (const f of freqs) {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        osc.type = "sine";
        osc.frequency.value = f;
        gain.gain.value = 0.14;
        osc.connect(gain);
        gain.connect(lp);
        osc.start();
        this.activeNodes.push(osc, gain);
      }
    }
  }

  public setVolume(val: number) {
    this.volume = Math.max(0, Math.min(1, val));
    if (this.masterGain && this.ctx) {
      this.masterGain.gain.setTargetAtTime(this.volume, this.ctx.currentTime, 0.04);
    }
  }
}

export const ambientAudio = new AmbientAudioEngine();
