<script lang="ts">
  import { store } from '../state/app.svelte';
  import { api } from '../api/client';
  import { Lock, Unlock, X } from '@lucide/svelte';

  let passphrase = $state('');
  let confirm = $state('');
  let errorMsg = $state('');
  let busy = $state(false);

  async function submit(e: Event) {
    e.preventDefault();
    errorMsg = '';
    busy = true;
    try {
      if (!store.vaultStatus.configured) {
        if (passphrase.length < 6) {
          errorMsg = 'Passphrase must be at least 6 characters.';
          return;
        }
        if (passphrase !== confirm) {
          errorMsg = 'Passphrases do not match.';
          return;
        }
        store.vaultStatus = await api.setupVault(passphrase);
        store.showToast('Vault created (Argon2id + XChaCha20)');
      } else {
        store.vaultStatus = await api.unlockVault(passphrase);
        store.showToast('Vault unlocked');
      }
      passphrase = '';
      confirm = '';
      store.vaultModalOpen = false;
      store.bumpIdleTimer();
      if (store.lockedNoteId) {
        await store.selectNote(store.lockedNoteId);
      }
    } catch (err: unknown) {
      errorMsg = (err as { message?: string })?.message ?? 'Vault error';
      await store.refreshVaultStatus();
    } finally {
      busy = false;
    }
  }
</script>

{#if store.vaultModalOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay" onclick={() => (store.vaultModalOpen = false)}>
    <div class="modal chassis-frame" role="dialog" aria-label="Encrypted Vault" tabindex="-1" onclick={(e) => e.stopPropagation()}>
      <div class="head">
        <span class="font-dot title">
          {store.vaultStatus.configured ? 'UNLOCK VAULT' : 'SETUP VAULT'}
        </span>
        <button type="button" class="close-btn" aria-label="Close" onclick={() => (store.vaultModalOpen = false)}>
          <X size={16} />
        </button>
      </div>

      <p class="desc">
        {store.vaultStatus.configured
          ? 'Enter your passphrase to decrypt locked notes in memory. Keys are zeroized automatically on lock.'
          : 'Protect sensitive notes with Argon2id + XChaCha20-Poly1305 encryption. Locked notes are scrubbed from search.'}
      </p>

      <form onsubmit={submit} class="form">
        <input
          type="password"
          class="input font-mono"
          placeholder="Master passphrase (min 6 chars)"
          bind:value={passphrase}
          autocomplete="off"
        />
        {#if !store.vaultStatus.configured}
          <input
            type="password"
            class="input font-mono"
            placeholder="Confirm passphrase"
            bind:value={confirm}
            autocomplete="off"
          />
        {/if}

        {#if errorMsg}
          <div class="err font-mono">{errorMsg}</div>
        {/if}
        {#if store.vaultStatus.retry_after_secs > 0}
          <div class="err font-mono">Rate-limited: wait {store.vaultStatus.retry_after_secs}s</div>
        {/if}

        <button type="submit" class="submit-btn font-mono" disabled={busy}>
          {#if store.vaultStatus.configured}
            <Unlock size={14} /> UNLOCK
          {:else}
            <Lock size={14} /> ENABLE VAULT
          {/if}
        </button>
      </form>
    </div>
  </div>
{/if}

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.7);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
    z-index: 75;
  }

  .modal {
    width: 100%;
    max-width: 400px;
    max-height: 90dvh;
    overflow-y: auto;
    padding: 18px 20px;
    border-radius: var(--radius-lg);
    background: var(--bg-surface-1);
    border: 1px solid var(--border-strong);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .title {
    font-size: 18px;
    font-weight: 700;
  }

  .close-btn {
    color: var(--fg-muted);
    width: 28px;
    height: 28px;
    border-radius: 9999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .desc {
    margin: 0;
    font-size: 12px;
    color: var(--fg-secondary);
    line-height: 1.5;
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .input {
    padding: 9px 11px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-strong);
    background: var(--bg-canvas);
    font-size: 12px;
  }

  .err {
    font-size: 10.5px;
    color: var(--accent-red);
    background: var(--accent-red-soft);
    padding: 5px 8px;
    border-radius: var(--radius-xs);
  }

  .submit-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 9px 14px;
    border-radius: var(--radius-pill);
    background: var(--invert-bg);
    color: var(--invert-fg);
    font-size: 11px;
    font-weight: 600;
    margin-top: 4px;
  }
</style>
