<script lang="ts">
  import { store } from '../state/app.svelte';
  import { api } from '../api/client';
  import type { AppSettings, DocType, ThemeId } from '../api/types';
  import { X, RefreshCw, Download, Upload, Lock, Unlink } from '@lucide/svelte';

  const THEMES: Array<{ id: ThemeId; name: string; desc: string; bg: string; fg: string; bay: string }> = [
    { id: 'oled-pure', name: 'OLED PURE', desc: 'Nothing OS 3.0/4.0 software minimalism', bg: '#000000', fg: '#ffffff', bay: '#09090a' },
    { id: 'chassis-3a', name: 'CHASSIS (3a) PRO', desc: 'Machined glass plates, screws & periscope ring', bg: '#0f1115', fg: '#f2f4f7', bay: '#040507' },
    { id: 'recorder-x', name: 'RECORDER // X', desc: 'Sharp instrument panel & millimeter ticks', bg: '#060607', fg: '#fcfcfc', bay: '#121215' },
    { id: 'eink-paper', name: 'E-INK PAPER', desc: 'Warm low-glare matte folio reader', bg: '#f5f3eb', fg: '#141413', bay: '#e4e0d4' },
  ];

  const DOC_DEFAULTS: Array<{ id: DocType; label: string }> = [
    { id: 'rich', label: 'RICH' },
    { id: 'markdown', label: 'MARKDOWN' },
    { id: 'latex', label: 'LATEX' },
  ];

  const SIDEBAR_MODULES: Array<{ key: keyof AppSettings; title: string; desc: string }> = [
    { key: 'show_daily_note', title: 'Daily Note', desc: 'Quick button to jump to today’s date-stamped log' },
    { key: 'show_smart_folders', title: 'Smart Folders', desc: 'Rule-based dynamic views (Pinned, Markdown, LaTeX, Recent)' },
    { key: 'show_tags', title: 'Tags Browser', desc: 'Show #inline tags section in the left sidebar' },
    { key: 'show_attachments', title: 'Attachments Browser', desc: 'Global gallery of images, sketches, PDFs & audio' },
    { key: 'show_graph', title: 'Knowledge Graph', desc: 'Monochrome visual map of [[Wiki-Links]] between notes' },
    { key: 'show_vault', title: 'Vault Shortcut', desc: 'Show Encrypted Vault status row in the left sidebar' },
  ];

  let gdriveClientId = $state('');
  let syncFolderPath = $state('');
  let syncPassphrase = $state('');
  let backupPassphrase = $state('');
  let oauthUrl = $state('');
  let importFileInput = $state<HTMLInputElement | null>(null);
  let mdImportInput = $state<HTMLInputElement | null>(null);

  $effect(() => {
    if (store.settingsOpen) {
      gdriveClientId = store.settings.gdrive_client_id;
      syncFolderPath = store.settings.sync_folder_path;
    }
  });

  function toggleBool(key: keyof AppSettings) {
    const next = store.settings[key] === 'true' ? 'false' : 'true';
    void store.setSetting(key, next as AppSettings[typeof key]);
  }

  async function saveSyncPaths() {
    await store.setSetting('gdrive_client_id', gdriveClientId.trim());
    await store.setSetting('sync_folder_path', syncFolderPath.trim());
    store.showToast('Sync configuration saved');
  }

  async function connectGoogleDrive() {
    try {
      const url = await api.startGdriveOauth(gdriveClientId.trim());
      oauthUrl = url;
      window.open(url, '_blank', 'noopener,noreferrer');
      store.showToast('Complete Google sign-in in browser');
    } catch (e: unknown) {
      store.showToast((e as { message?: string })?.message ?? 'OAuth failed');
    }
  }

  async function disconnectGdrive() {
    await api.disconnectGdrive();
    oauthUrl = '';
    await store.refreshSyncStatus();
    store.showToast('Google Drive disconnected');
  }

  async function exportBackupFile() {
    try {
      const json = await api.exportBackup(backupPassphrase.trim() || undefined);
      const blob = new Blob([json], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `slate0-backup-${new Date().toISOString().slice(0, 10)}.slate0backup`;
      a.click();
      URL.revokeObjectURL(url);
      store.showToast(backupPassphrase.trim() ? 'Encrypted backup exported' : 'Backup exported');
    } catch (e: unknown) {
      store.showToast((e as { message?: string })?.message ?? 'Export failed');
    }
  }

  async function handleImportBackup(e: Event) {
    const file = (e.target as HTMLInputElement).files?.[0];
    if (!file) return;
    try {
      const raw = await file.text();
      const rep = await api.importBackup(raw, backupPassphrase.trim() || undefined);
      await Promise.all([store.refreshSidebar(), store.refreshNotes()]);
      store.showToast(`Imported ${rep.notes_imported} notes, ${rep.folders_imported} folders`);
    } catch (err: unknown) {
      store.showToast((err as { message?: string })?.message ?? 'Import failed');
    }
    (e.target as HTMLInputElement).value = '';
  }

  async function handleImportMarkdown(e: Event) {
    const files = (e.target as HTMLInputElement).files;
    if (!files?.length) return;
    let count = 0;
    for (const file of Array.from(files)) {
      const text = await file.text();
      const isTex = file.name.toLowerCase().endsWith('.tex');
      const title = file.name.replace(/\.(md|markdown|tex|txt)$/i, '');
      await store.createNote({ title, doc_type: isTex ? 'latex' : 'markdown', content: text });
      count++;
    }
    store.showToast(`Imported ${count} file(s)`);
    (e.target as HTMLInputElement).value = '';
  }
</script>

{#if store.settingsOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay" onclick={() => (store.settingsOpen = false)}>
    <div class="modal" role="dialog" aria-label="Settings and themes" tabindex="-1" onclick={(e) => e.stopPropagation()}>
      <div class="modal-head">
        <span class="font-dot title">SETTINGS</span>
        <button type="button" class="close-btn" aria-label="Close" onclick={() => (store.settingsOpen = false)}>
          <X size={18} />
        </button>
      </div>

      <div class="tab-bar">
        {#each ['themes', 'sidebar', 'editor', 'vault', 'sync', 'backup'] as t}
          <button
            type="button"
            class={['t-btn', 'font-mono', store.settingsTab === t && 'active']}
            onclick={() => (store.settingsTab = t as typeof store.settingsTab)}
          >{t.toUpperCase()}</button>
        {/each}
      </div>

      <div class="modal-body">
        {#if store.settingsTab === 'themes'}
          <div class="label font-mono">BUILT-IN NOTHING HARDWARE & SOFTWARE THEMES</div>
          <div class="theme-grid">
            {#each THEMES as t (t.id)}
              <button
                type="button"
                class={['theme-card', store.settings.theme === t.id && 'active']}
                onclick={() => void store.setSetting('theme', t.id)}
              >
                <div class="hw-preview" style={`background: ${t.bay}; color: ${t.fg}`}>
                  {#if t.id === 'chassis-3a'}
                    <svg viewBox="0 0 180 48" class="hw-svg" aria-hidden="true">
                      <rect x="6" y="6" width="54" height="36" rx="6" fill={t.bg} stroke={t.fg} stroke-opacity="0.28" />
                      <rect x="66" y="6" width="108" height="36" rx="6" fill={t.bg} stroke={t.fg} stroke-opacity="0.28" />
                      <circle cx="148" cy="24" r="11" fill="none" stroke={t.fg} stroke-opacity="0.6" stroke-dasharray="2 2" />
                      <circle cx="148" cy="24" r="5" fill="none" stroke={t.fg} />
                      <rect x="16" y="15" width="22" height="5" rx="2.5" fill={t.fg} />
                      <rect x="16" y="26" width="6" height="6" rx="1" fill="#d71921" />
                    </svg>
                  {:else if t.id === 'recorder-x'}
                    <svg viewBox="0 0 180 48" class="hw-svg" aria-hidden="true">
                      <rect x="4" y="4" width="172" height="40" rx="2" fill={t.bg} stroke={t.fg} stroke-opacity="0.35" />
                      <line x1="4" y1="14" x2="176" y2="14" stroke={t.fg} stroke-opacity="0.3" stroke-dasharray="1 5" stroke-width="4" />
                      <rect x="16" y="24" width="3" height="12" fill={t.fg} />
                      <rect x="23" y="20" width="3" height="16" fill={t.fg} />
                      <rect x="30" y="26" width="3" height="10" fill={t.fg} />
                      <rect x="37" y="22" width="3" height="14" fill="#d71921" />
                      <rect x="44" y="27" width="3" height="9" fill={t.fg} />
                      <rect x="51" y="23" width="3" height="13" fill={t.fg} />
                    </svg>
                  {:else if t.id === 'oled-pure'}
                    <svg viewBox="0 0 180 48" class="hw-svg" aria-hidden="true">
                      <rect x="0" y="0" width="180" height="48" rx="4" fill={t.bg} />
                      <rect x="12" y="12" width="62" height="10" rx="5" fill={t.fg} />
                      <rect x="12" y="28" width="90" height="8" rx="4" fill={t.fg} fill-opacity="0.22" />
                      <circle cx="158" cy="17" r="4" fill="#d71921" />
                      <circle cx="144" cy="32" r="2" fill={t.fg} />
                      <circle cx="152" cy="32" r="2" fill={t.fg} />
                      <circle cx="160" cy="32" r="2" fill={t.fg} fill-opacity="0.35" />
                    </svg>
                  {:else}
                    <svg viewBox="0 0 180 48" class="hw-svg" aria-hidden="true">
                      <rect x="10" y="6" width="160" height="36" rx="3" fill={t.bg} stroke={t.fg} stroke-opacity="0.25" />
                      <line x1="22" y1="18" x2="112" y2="18" stroke={t.fg} stroke-width="2" />
                      <line x1="22" y1="26" x2="146" y2="26" stroke={t.fg} stroke-opacity="0.4" stroke-dasharray="2 2" />
                      <line x1="22" y1="33" x2="96" y2="33" stroke={t.fg} stroke-opacity="0.4" stroke-dasharray="2 2" />
                      <circle cx="156" cy="18" r="3" fill="#d71921" />
                    </svg>
                  {/if}
                </div>
                <div class="t-name font-mono">{t.name}</div>
                <div class="t-desc">{t.desc}</div>
              </button>
            {/each}
          </div>

          <div class="setting-row">
            <div>
              <div class="s-title">Appearance</div>
              <div class="s-sub">True black dark mode or crisp light mode</div>
            </div>
            <div class="seg">
              <button type="button" class={['seg-btn', 'font-mono', store.settings.mode === 'dark' && 'active']} onclick={() => void store.setSetting('mode', 'dark')}>DARK</button>
              <button type="button" class={['seg-btn', 'font-mono', store.settings.mode === 'light' && 'active']} onclick={() => void store.setSetting('mode', 'light')}>LIGHT</button>
            </div>
          </div>

          <div class="setting-row">
            <div>
              <div class="s-title">Exposed Hardware Details</div>
              <div class="s-sub">Backglass traces, screw heads, ruler ticks & camera etching</div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={store.settings.hardware === 'exposed'}
              aria-label="Toggle exposed hardware details"
              class={['n-switch', store.settings.hardware === 'exposed' && 'on']}
              onclick={() => void store.setSetting('hardware', store.settings.hardware === 'exposed' ? 'minimal' : 'exposed')}
            ><span class="n-switch-thumb"></span></button>
          </div>

          <div class="setting-row">
            <div>
              <div class="s-title">Default Mobile View</div>
              <div class="s-sub">Notes list or 2-column Bento grid on phones</div>
            </div>
            <div class="seg">
              <button type="button" class={['seg-btn', 'font-mono', store.settings.mobile_view === 'list' && 'active']} onclick={() => void store.setSetting('mobile_view', 'list')}>LIST</button>
              <button type="button" class={['seg-btn', 'font-mono', store.settings.mobile_view === 'grid' && 'active']} onclick={() => void store.setSetting('mobile_view', 'grid')}>GRID</button>
            </div>
          </div>
        {:else if store.settingsTab === 'sidebar'}
          <div class="info-box font-mono">
            MINIMAL BY DEFAULT • CORE ITEMS (ALL NOTES, PINNED, FOLDERS, TRASH) STAY VISIBLE
          </div>
          {#each SIDEBAR_MODULES as mod (mod.key)}
            <div class="setting-row">
              <div>
                <div class="s-title">{mod.title}</div>
                <div class="s-sub">{mod.desc}</div>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={store.settings[mod.key] === 'true'}
                aria-label={`Toggle ${mod.title}`}
                class={['n-switch', store.settings[mod.key] === 'true' && 'on']}
                onclick={() => toggleBool(mod.key)}
              ><span class="n-switch-thumb"></span></button>
            </div>
          {/each}
        {:else if store.settingsTab === 'editor'}
          <div class="setting-row top">
            <div>
              <div class="s-title">Default New Note Mode</div>
              <div class="s-sub">Always changeable per note via Note Settings (⋯)</div>
            </div>
            <div class="seg">
              {#each DOC_DEFAULTS as d}
                <button
                  type="button"
                  class={['seg-btn', 'font-mono', store.settings.default_doc_type === d.id && 'active']}
                  onclick={() => void store.setSetting('default_doc_type', d.id)}
                >{d.label}</button>
              {/each}
            </div>
          </div>

          <div class="setting-row">
            <div>
              <div class="s-title">Auto-Sort Completed Checklists</div>
              <div class="s-sub">Move checked items to the bottom automatically</div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={store.settings.auto_sort_checklists === 'true'}
              aria-label="Toggle auto-sort checklists"
              class={['n-switch', store.settings.auto_sort_checklists === 'true' && 'on']}
              onclick={() => toggleBool('auto_sort_checklists')}
            ><span class="n-switch-thumb"></span></button>
          </div>

          <div class="setting-row">
            <div>
              <div class="s-title">Strict Monochrome Highlights</div>
              <div class="s-sub">Convert all 5 highlight colors to pure grayscale</div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={store.settings.mono_highlights === 'true'}
              aria-label="Toggle monochrome highlights"
              class={['n-switch', store.settings.mono_highlights === 'true' && 'on']}
              onclick={() => toggleBool('mono_highlights')}
            ><span class="n-switch-thumb"></span></button>
          </div>
        {:else if store.settingsTab === 'vault'}
          <div class="info-box font-mono">
            STATUS: {!store.vaultStatus.configured ? 'NOT CONFIGURED' : store.vaultStatus.unlocked ? 'UNLOCKED' : 'LOCKED'} • ARGON2ID + XCHACHA20-POLY1305
          </div>
          <div class="action-row">
            <button
              type="button"
              class="btn-primary font-mono"
              onclick={() => {
                if (store.vaultStatus.unlocked) void store.lockVault(false);
                else store.vaultModalOpen = true;
              }}
            >
              <Lock size={13} />
              {!store.vaultStatus.configured ? 'SETUP VAULT' : store.vaultStatus.unlocked ? 'LOCK NOW' : 'UNLOCK VAULT'}
            </button>
          </div>
          <div class="setting-row">
            <div>
              <div class="s-title">Idle Auto-Lock Timeout</div>
              <div class="s-sub">Zeroizes vault key automatically after inactivity</div>
            </div>
            <select
              class="sel font-mono"
              value={store.settings.vault_auto_lock_mins}
              onchange={(e) => void store.setSetting('vault_auto_lock_mins', (e.target as HTMLSelectElement).value as typeof store.settings.vault_auto_lock_mins)}
            >
              <option value="1">1 MIN</option>
              <option value="5">5 MIN</option>
              <option value="15">15 MIN</option>
              <option value="30">30 MIN</option>
              <option value="0">NEVER</option>
            </select>
          </div>
          <div class="s-sub">Panic lock shortcut anytime: <span class="font-mono">Cmd/Ctrl + Shift + L</span></div>
        {:else if store.settingsTab === 'sync'}
          <div class="info-box font-mono">
            {store.syncStatus.last_result} • DEVICE {store.syncStatus.device_id.slice(0, 8)}
          </div>

          <div class="label font-mono">1. FREE GOOGLE DRIVE SYNC (HIDDEN appDataFolder)</div>
          <input type="text" class="field font-mono" placeholder="OAuth Desktop Client ID (*.apps.googleusercontent.com)" bind:value={gdriveClientId} />
          <div class="s-sub">Uses PKCE S256 directly to your Google Drive app folder. Zero servers, \$0 cost.</div>

          <div class="action-row">
            <button type="button" class="btn-secondary font-mono" onclick={saveSyncPaths}>SAVE CONFIG</button>
            {#if !store.syncStatus.gdrive_connected}
              <button type="button" class="btn-primary font-mono" onclick={connectGoogleDrive}>CONNECT GOOGLE DRIVE</button>
            {:else}
              <button type="button" class="btn-secondary font-mono" onclick={disconnectGdrive}><Unlink size={12} /> DISCONNECT</button>
            {/if}
          </div>
          {#if oauthUrl}
            <div class="s-sub font-mono">Complete sign-in in your browser window to finish linking Google Drive.</div>
          {/if}

          <div class="label font-mono">2. LOCAL / CLOUD FOLDER SYNC (ICLOUD, ONEDRIVE, SYNCTHING)</div>
          <input type="text" class="field font-mono" placeholder="/Users/you/Library/Mobile Documents/.../SLATE0Sync" bind:value={syncFolderPath} />

          <div class="label font-mono">OPTIONAL END-TO-END ENCRYPTION PASSPHRASE</div>
          <input type="password" class="field font-mono" placeholder="Encrypts CRDT deltas before upload (optional)" bind:value={syncPassphrase} autocomplete="off" />

          <div class="action-row">
            <button type="button" class="btn-primary font-mono" disabled={store.syncing} onclick={() => store.triggerSync(syncPassphrase.trim() || undefined)}>
              <RefreshCw size={13} /> {store.syncing ? 'SYNCING…' : 'SYNC NOW'}
            </button>
          </div>
        {:else}
          <input type="file" accept=".slate0backup,.json" bind:this={importFileInput} class="sr-only" onchange={handleImportBackup} />
          <input type="file" accept=".md,.markdown,.tex,.txt" multiple bind:this={mdImportInput} class="sr-only" onchange={handleImportMarkdown} />

          <div class="label font-mono">BACKUP ARCHIVE (.slate0backup)</div>
          <input type="password" class="field font-mono" placeholder="Optional encryption passphrase for backup" bind:value={backupPassphrase} autocomplete="off" />
          <div class="action-row">
            <button type="button" class="btn-primary font-mono" onclick={exportBackupFile}>
              <Download size={13} /> EXPORT BACKUP
            </button>
            <button type="button" class="btn-secondary font-mono" onclick={() => importFileInput?.click()}>
              <Upload size={13} /> RESTORE BACKUP
            </button>
          </div>

          <div class="setting-row">
            <div>
              <div class="s-title">Import Markdown / LaTeX Files</div>
              <div class="s-sub">Import `.md`, `.tex`, or `.txt` files directly from your computer</div>
            </div>
            <button type="button" class="btn-secondary font-mono" onclick={() => mdImportInput?.click()}>
              <Upload size={13} /> IMPORT FILES
            </button>
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.66);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
    z-index: 65;
  }

  .modal {
    width: 100%;
    max-width: 620px;
    max-height: 88vh;
    border-radius: var(--radius-lg);
    background: var(--bg-surface-1);
    border: 1px solid var(--border-strong);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 20px;
    border-bottom: var(--section-rule);
  }

  .title {
    font-size: 20px;
    font-weight: 700;
  }

  .close-btn {
    color: var(--fg-secondary);
    width: 30px;
    height: 30px;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .tab-bar {
    display: flex;
    gap: 4px;
    padding: 8px 20px;
    border-bottom: var(--section-rule);
    overflow-x: auto;
  }

  .t-btn {
    font-size: 9.5px;
    letter-spacing: 0.06em;
    padding: 5px 11px;
    border-radius: var(--radius-pill);
    color: var(--fg-secondary);
    flex-shrink: 0;
  }

  .t-btn.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
    font-weight: 600;
  }

  .modal-body {
    overflow-y: auto;
    padding: 16px 20px 22px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .label {
    font-size: 9.5px;
    letter-spacing: 0.08em;
    color: var(--fg-muted);
    margin-top: 4px;
  }

  .theme-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 9px;
  }

  .theme-card {
    text-align: left;
    padding: 10px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .theme-card.active {
    border-color: var(--invert-bg);
    box-shadow: inset 0 0 0 1px var(--invert-bg);
  }

  .hw-preview {
    height: 52px;
    border-radius: 6px;
    border: 1px solid var(--border-hairline);
    overflow: hidden;
  }

  .hw-svg {
    width: 100%;
    height: 100%;
    display: block;
  }

  .t-name {
    font-size: 11px;
    font-weight: 600;
  }

  .t-desc {
    font-size: 11px;
    color: var(--fg-secondary);
  }

  .setting-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-top: 10px;
    border-top: var(--section-rule);
    flex-wrap: wrap;
  }

  .setting-row.top {
    border-top: none;
    padding-top: 0;
  }

  .s-title {
    font-size: 13px;
    font-weight: 500;
  }

  .s-sub {
    font-size: 11px;
    color: var(--fg-muted);
  }

  .seg {
    display: inline-flex;
    padding: 2px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
    gap: 2px;
  }

  .seg-btn {
    font-size: 9.5px;
    letter-spacing: 0.05em;
    padding: 4px 10px;
    border-radius: var(--radius-pill);
    color: var(--fg-secondary);
  }

  .seg-btn.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
    font-weight: 600;
  }

  .info-box {
    font-size: 10px;
    letter-spacing: 0.06em;
    padding: 8px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
    color: var(--fg-secondary);
  }

  .field,
  .sel {
    font-size: 11.5px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-strong);
    background: var(--bg-canvas);
    color: var(--fg-primary);
  }

  .action-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .btn-primary,
  .btn-secondary {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.05em;
    padding: 7px 14px;
    border-radius: var(--radius-pill);
  }

  .btn-primary {
    background: var(--invert-bg);
    color: var(--invert-fg);
  }

  .btn-secondary {
    border: 1px solid var(--border-strong);
    background: var(--bg-canvas);
    color: var(--fg-primary);
  }

  @media (max-width: 600px) {
    .overlay {
      padding: 10px;
    }
    .modal {
      max-height: 90dvh;
    }
    .modal-head {
      padding: 12px 14px;
    }
    .tab-bar {
      padding: 8px 14px;
    }
    .modal-body {
      padding: 14px 14px 20px;
    }
  }

  @media (max-width: 520px) {
    .theme-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
