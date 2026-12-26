<script lang="ts">
  import { store } from '../state/app.svelte';
  import { Mic, Square, Flag, X } from '@lucide/svelte';

  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();
  let recording = $state(false);
  let elapsedSec = $state(0);
  let chapters = $state<Array<{ sec: number; label: string }>>([]);
  let transcript = $state('');
  let bars = $state<number[]>(Array.from({ length: 36 }, () => 0.14));
  let mediaRecorder: MediaRecorder | null = null;
  let chunks: Blob[] = [];
  let audioCtx: AudioContext | null = null;
  let rafId = 0;
  let timerId: ReturnType<typeof setInterval> | null = null;
  let streamRef: MediaStream | null = null;

  function fmt(sec: number): string {
    const m = Math.floor(sec / 60);
    const s = sec % 60;
    return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  }

  async function startRec() {
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      streamRef = stream;
      chunks = [];
      elapsedSec = 0;
      chapters = [];
      const mr = new MediaRecorder(stream);
      mediaRecorder = mr;
      mr.ondataavailable = (e) => {
        if (e.data.size > 0) chunks.push(e.data);
      };
      mr.onstop = async () => {
        const blob = new Blob(chunks, { type: mr.mimeType || 'audio/webm' });
        const buf = await blob.arrayBuffer();
        const bytes = new Uint8Array(buf);
        let bin = '';
        for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
        const b64 = btoa(bin);
        const ext = blob.type.includes('ogg') ? 'ogg' : 'webm';
        await store.addAttachment({
          filename: `memo-${new Date().toISOString().slice(11, 19).replace(/:/g, '')}.${ext}`,
          kind: 'audio',
          data_base64: b64,
          transcript_json: JSON.stringify({ transcript, chapters, durationSec: elapsedSec }),
        });
        cleanup();
        onClose();
      };
      mr.start();
      recording = true;

      // Live dot-matrix waveform (runs ONLY while recording -> 0.0% idle CPU)
      audioCtx = new AudioContext();
      const src = audioCtx.createMediaStreamSource(stream);
      const analyser = audioCtx.createAnalyser();
      analyser.fftSize = 64;
      src.connect(analyser);
      const freq = new Uint8Array(analyser.frequencyBinCount);
      const tick = () => {
        if (!recording) return;
        analyser.getByteFrequencyData(freq);
        bars = Array.from({ length: 36 }, (_, idx) => {
          const v = freq[idx % freq.length] / 255;
          return Math.max(0.12, Math.min(1, v));
        });
        rafId = requestAnimationFrame(tick);
      };
      rafId = requestAnimationFrame(tick);
      timerId = setInterval(() => {
        elapsedSec += 1;
      }, 1000);
    } catch {
      store.showToast('Microphone permission denied or unavailable');
    }
  }

  function stopRec() {
    if (mediaRecorder && mediaRecorder.state !== 'inactive') {
      recording = false;
      mediaRecorder.stop();
    } else {
      cleanup();
      onClose();
    }
  }

  function addChapter() {
    chapters = [...chapters, { sec: elapsedSec, label: `Marker ${chapters.length + 1}` }];
  }

  function cleanup() {
    recording = false;
    if (rafId) cancelAnimationFrame(rafId);
    if (timerId) clearInterval(timerId);
    streamRef?.getTracks().forEach((t) => t.stop());
    void audioCtx?.close();
    audioCtx = null;
    streamRef = null;
    rafId = 0;
    timerId = null;
  }

  $effect(() => () => cleanup());
</script>

<div class="recorder-card chassis-frame">
  <div class="rec-top">
    <div class="rec-status">
      <span class={['led', recording && 'live']}></span>
      <span class="font-mono label">{recording ? 'RECORDING' : 'RECORDER // READY'}</span>
    </div>
    <span class="font-dot timer">{fmt(elapsedSec)}</span>
    <button type="button" class="x-btn" aria-label="Close recorder" onclick={() => { cleanup(); onClose(); }}>
      <X size={14} />
    </button>
  </div>

  <div class="wave-row" aria-hidden="true">
    {#each bars as level, i (i)}
      <div class="wave-col" style={`height: ${Math.round(level * 100)}%`}></div>
    {/each}
  </div>

  <div class="rec-controls">
    {#if !recording}
      <button type="button" class="rec-btn primary font-mono" onclick={startRec}>
        <Mic size={14} /> RECORD
      </button>
    {:else}
      <button type="button" class="rec-btn font-mono" onclick={addChapter}>
        <Flag size={13} /> MARK ({chapters.length})
      </button>
      <button type="button" class="rec-btn stop font-mono" onclick={stopRec}>
        <Square size={13} /> STOP & SAVE
      </button>
    {/if}
  </div>

  <textarea
    class="transcript-box font-mono"
    placeholder="Optional notes or transcript indexed in search…"
    bind:value={transcript}
  ></textarea>
</div>

<style>
  .recorder-card {
    margin: 0 20px 10px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface-1);
    display: flex;
    flex-direction: column;
    gap: 10px;
    flex-shrink: 0;
  }

  .rec-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .rec-status {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }

  .led {
    width: 7px;
    height: 7px;
    border-radius: 9999px;
    background: var(--fg-muted);
  }

  .led.live {
    background: var(--accent-red);
  }

  .label {
    font-size: 9.5px;
    letter-spacing: 0.08em;
    color: var(--fg-secondary);
  }

  .timer {
    font-size: 18px;
    font-weight: 700;
  }

  .x-btn {
    color: var(--fg-muted);
    width: 24px;
    height: 24px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .wave-row {
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 3px;
    padding: 0 2px;
  }

  .wave-col {
    flex: 1;
    min-height: 4px;
    border-radius: 9999px;
    background: var(--fg-primary);
    opacity: 0.85;
  }

  .rec-controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .rec-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 10px;
    font-weight: 600;
    padding: 6px 12px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-2);
    color: var(--fg-primary);
  }

  .rec-btn.primary {
    background: var(--invert-bg);
    color: var(--invert-fg);
    border-color: var(--invert-bg);
  }

  .rec-btn.stop {
    background: var(--accent-red);
    color: #fff;
    border-color: var(--accent-red);
  }

  .transcript-box {
    min-height: 44px;
    max-height: 90px;
    resize: vertical;
    font-size: 11px;
    padding: 6px 9px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
    color: var(--fg-primary);
    outline: none;
  }
</style>
