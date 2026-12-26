<script lang="ts">
  import { store } from '../state/app.svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Search, Sun, Moon, Settings, Lock, Unlock } from '@lucide/svelte';

  const THEME_TAGS: Record<string, string> = {
    'oled-pure': 'OLED // 01',
    'chassis-3a': '3A-PRO // GLASS',
    'recorder-x': 'REC // X',
    'eink-paper': 'E-INK // 04',
  };

  let themeTag = $derived(THEME_TAGS[store.settings.theme] ?? 'MONO // 01');
  const isMac = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform);

  function toggleMode() {
    void store.setSetting('mode', store.settings.mode === 'dark' ? 'light' : 'dark');
  }

  function onBarDoubleClick() {
    if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
      void getCurrentWindow().toggleMaximize();
    }
  }
</script>

<header class={['topbar', isMac && 'mac-inset']} data-tauri-drag-region>
  <div class="tb-left" data-tauri-drag-region>
    <span class="wordmark font-dot" data-tauri-drag-region>SLATE(0)</span>
    <span class="signal-dot" aria-hidden="true"></span>
    <span class="serial font-mono" data-tauri-drag-region>{themeTag}</span>
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="tb-drag-center" data-tauri-drag-region ondblclick={onBarDoubleClick}>
    <div class="ruler-scale" aria-hidden="true"></div>
    <button
      type="button"
      class="cmd-pill font-mono"
      onclick={() => (store.commandOpen = true)}
      title="Search or run command (Cmd/Ctrl + K)"
    >
      <Search size={11} />
      <span>SEARCH</span>
      <span class="kbd">⌘K</span>
    </button>
  </div>

  <div class="tb-right">
    {#if store.vaultStatus.configured}
      <button
        type="button"
        class={['tb-icon', store.vaultStatus.unlocked && 'accent']}
        title={store.vaultStatus.unlocked ? 'Lock Vault (Cmd+Shift+L)' : 'Unlock Vault'}
        onclick={() => {
          if (store.vaultStatus.unlocked) void store.lockVault(false);
          else store.vaultModalOpen = true;
        }}
      >
        {#if store.vaultStatus.unlocked}<Unlock size={13} />{:else}<Lock size={13} />{/if}
      </button>
    {/if}

    <button type="button" class="tb-icon" onclick={toggleMode} title="Toggle dark/light mode">
      {#if store.settings.mode === 'dark'}<Sun size={13} />{:else}<Moon size={13} />{/if}
    </button>

    <button
      type="button"
      class="tb-icon"
      onclick={() => {
        store.settingsTab = 'themes';
        store.settingsOpen = true;
      }}
      title="Settings & themes"
    >
      <Settings size={13} />
    </button>
  </div>
</header>

<style>
  .topbar {
    height: 38px;
    width: 100%;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 12px 0 14px;
    background: var(--topbar-bg, var(--bg-surface-1));
    border-bottom: 1px solid var(--border-hairline);
    box-shadow: inset 0 -1px 0 var(--bevel-highlight);
    position: relative;
    user-select: none;
    -webkit-user-select: none;
    z-index: 25;
  }

  .topbar.mac-inset {
    padding-left: 80px;
  }

  /* Precision millimeter ruler seam visible on RECORDER // X & CHASSIS (3a) PRO */
  :global([data-theme="recorder-x"]) .topbar::after,
  :global([data-theme="chassis-3a"][data-hardware="exposed"]) .topbar::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 4px;
    background-image: repeating-linear-gradient(
      to right,
      var(--border-strong) 0,
      var(--border-strong) 1px,
      transparent 1px,
      transparent 8px
    );
    opacity: 0.45;
    pointer-events: none;
  }

  :global([data-theme="chassis-3a"]) .topbar {
    background: var(--chassis-bay);
    border-bottom: none;
    box-shadow: none;
    height: 40px;
  }

  .tb-left {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .wordmark {
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--fg-primary);
  }

  .serial {
    font-size: 9px;
    letter-spacing: 0.09em;
    color: var(--fg-muted);
    padding: 1px 6px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
  }

  .tb-drag-center {
    flex: 1;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    position: relative;
    padding: 0 12px;
    min-width: 0;
  }

  .ruler-scale {
    display: none;
    position: absolute;
    inset: 0 24px;
    background-image: repeating-linear-gradient(
      to right,
      var(--border-hairline) 0,
      var(--border-hairline) 1px,
      transparent 1px,
      transparent 12px
    );
    opacity: 0.3;
    pointer-events: none;
  }

  :global([data-theme="recorder-x"][data-hardware="exposed"]) .ruler-scale {
    display: block;
  }

  .cmd-pill {
    position: relative;
    z-index: 2;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 9.5px;
    letter-spacing: 0.07em;
    color: var(--fg-secondary);
    padding: 3px 10px 3px 9px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
  }

  .cmd-pill:hover {
    border-color: var(--border-strong);
    color: var(--fg-primary);
  }

  .kbd {
    font-size: 8.5px;
    padding: 0 4px;
    border-radius: 3px;
    background: var(--bg-surface-2);
    color: var(--fg-muted);
  }

  .tb-right {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .tb-icon {
    width: 26px;
    height: 24px;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-secondary);
    border: 1px solid transparent;
  }

  .tb-icon:hover {
    color: var(--fg-primary);
    background: var(--bg-surface-2);
    border-color: var(--border-hairline);
  }

  .tb-icon.accent {
    color: var(--accent-red);
  }

  @media (max-width: 899px) {
    .topbar {
      display: none;
    }
  }
</style>
