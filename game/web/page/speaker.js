// The game's sound to the speaker: a ring in its memory, laid out by shoal_audio's page.rs.
class Speaker extends AudioWorkletProcessor {
  constructor({ processorOptions: { memory, ring, frames } }) {
    super();
    this.counts = new Uint32Array(memory.buffer, ring, 2);
    this.samples = new Float32Array(memory.buffer, ring + 8, frames * 2);
    this.frames = frames;
  }

  process(_, [[left, right]]) {
    const read = Atomics.load(this.counts, 1);
    const ready = (Atomics.load(this.counts, 0) - read) >>> 0;
    const taken = Math.min(ready, left.length);
    for (let n = 0; n < taken; n++) {
      const at = ((read + n) >>> 0) % this.frames;
      left[n] = this.samples[2 * at];
      right[n] = this.samples[2 * at + 1];
    }
    Atomics.store(this.counts, 1, (read + taken) >>> 0);
    return true;
  }
}

registerProcessor("speaker", Speaker);
