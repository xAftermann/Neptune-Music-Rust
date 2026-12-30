// Çıkış sınırlayıcısı. Bas yükseltmesi (ekolayzer, Bass Boost) örnekleri 0 dBFS üstüne taşırınca
// ses kartı tepeleri kırpıyor ve bas "patlıyordu". Kırpmak yerine kazanç, tepe gelmeden hemen önce
// yumuşakça indirilir; eşik altındaki ses hiç değişmez (yalnızca 5 ms gecikir).
(function () {
  'use strict';

  class LimiterCore {
    constructor(sampleRate, channels = 2, { ceiling = 0.98, lookaheadMs = 5, holdMs = 40, releaseMs = 200 } = {}) {
      this.ceiling = ceiling;
      this.length = Math.max(1, Math.round((sampleRate * lookaheadMs) / 1000));
      // Tutma süresi düşük frekansın bir yarım dalgasından uzundur; kazanç dalga içinde oynamaz.
      this.window = this.length + Math.round((sampleRate * holdMs) / 1000);
      this.release = 1 - Math.exp(-1 / ((sampleRate * releaseMs) / 1000));
      this.delay = Array.from({ length: channels }, () => new Float32Array(this.length));
      this.average = new Float64Array(this.length).fill(1);
      this.sum = this.length;
      this.position = 0;
      this.envelope = 1;
      // Kayan pencerenin en küçüğü: artan sıralı halka kuyruk.
      this.values = new Float64Array(this.window);
      this.times = new Float64Array(this.window);
      this.head = 0;
      this.count = 0;
      this.time = 0;
    }

    process(input, output, frames) {
      const size = this.window;
      for (let n = 0; n < frames; n++) {
        let peak = 0;
        for (let c = 0; c < this.delay.length; c++) {
          const sample = input[c] ? input[c][n] : 0;
          const level = sample < 0 ? -sample : sample;
          if (level > peak) peak = level;
        }
        const needed = peak > this.ceiling ? this.ceiling / peak : 1;

        if (this.count && this.times[this.head] <= this.time - size) {
          this.head = (this.head + 1) % size;
          this.count--;
        }
        while (this.count && this.values[(this.head + this.count - 1) % size] >= needed) this.count--;
        const tail = (this.head + this.count) % size;
        this.values[tail] = needed;
        this.times[tail] = this.time++;
        this.count++;

        const lowest = this.values[this.head];
        this.envelope = lowest < this.envelope ? lowest : this.envelope + (lowest - this.envelope) * this.release;
        const at = this.position;
        this.sum += this.envelope - this.average[at];
        this.average[at] = this.envelope;
        const gain = this.sum / this.length;

        const next = (at + 1) % this.length;
        for (let c = 0; c < this.delay.length; c++) {
          this.delay[c][at] = input[c] ? input[c][n] : 0;
          if (output[c]) output[c][n] = this.delay[c][next] * gain;
        }
        this.position = next;
      }
    }
  }

  if (typeof registerProcessor === 'function') {
    registerProcessor('neptune-limiter', class extends AudioWorkletProcessor {
      constructor() {
        super();
        this.core = new LimiterCore(sampleRate, 2);
      }

      process(inputs, outputs) {
        const output = outputs[0];
        this.core.process(inputs[0] || [], output, output[0].length);
        return true;
      }
    });
  }

  if (typeof module !== 'undefined' && module.exports) module.exports = { LimiterCore };
})();
