<script lang="ts">
  /**
   * settings_layout.xml — all eight NewPipe categories, in NewPipe's order.
   * Categories the browser genuinely cannot do (download storage, notification
   * channels, in-app updater) stay visible with an explanation rather than
   * silently disappearing.
   */
  import Icon from "#lib/components/Icon.svelte";
  import {
    clearHistory,
    exportSubscriptions,
    importSubscriptions,
    library,
    notify,
    saveSettings,
    settings,
  } from "#lib/state.svelte";
  import { pingProxy } from "#lib/rpc";
  import { ui } from "#lib/ui.svelte";

  let proxyStatus = $state<"unknown" | "ok" | "down">("unknown");

  $effect(() => {
    ui.showBack = true;
    ui.showMenu = false;
    ui.showSearch = false;
    ui.title = "Settings";
    ui.tabs = [];
  });

  function choose(kind: "theme" | "list" | "quality", value: string | number) {
    if (kind === "theme") settings.theme = value as any;
    if (kind === "list") settings.listMode = value as any;
    if (kind === "quality") settings.maxVideoHeight = Number(value);
    saveSettings();
  }

  async function testProxy() {
    proxyStatus = "unknown";
    const ok = await pingProxy(settings.proxyBase);
    proxyStatus = ok ? "ok" : "down";
  }

  async function doExport() {
    const json = await exportSubscriptions();
    const blob = new Blob([json], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "pwaPipe-subscriptions.json";
    a.click();
    URL.revokeObjectURL(url);
    notify(`Exported ${library.subs.length} subscriptions`);
  }

  function doImport(e: Event) {
    const file = (e.target as HTMLInputElement).files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = async () => {
      try {
        const added = await importSubscriptions(String(reader.result));
        notify(`Imported ${added} subscriptions`);
      } catch (err) {
        notify(`Import failed: ${err}`);
      }
    };
    reader.readAsText(file);
  }

  const themes = [
    { value: "auto", label: "Auto" },
    { value: "light", label: "Light" },
    { value: "dark", label: "Dark" },
    { value: "black", label: "Black" },
  ];
  const layouts = [
    { value: "list", label: "List" },
    { value: "card", label: "Card" },
  ];
  const qualities = [360, 480, 720, 1080, 1440, 2160];
</script>

<section>
  <h2>Appearance</h2>

  <div class="row row--column">
    <div class="row__label">Theme</div>
    <div class="segmented">
      {#each themes as t (t.value)}
        <button class:on={settings.theme === t.value} onclick={() => choose("theme", t.value)}>
          {t.label}
        </button>
      {/each}
    </div>
  </div>

  <div class="row row--column">
    <div class="row__label">List layout</div>
    <div class="segmented">
      {#each layouts as l (l.value)}
        <button class:on={settings.listMode === l.value} onclick={() => choose("list", l.value)}>
          {l.label}
        </button>
      {/each}
    </div>
  </div>
</section>

<section>
  <h2>Content</h2>
  <div class="row">
    <div>
      <div class="row__label">Proxy URL</div>
      <div class="row__sub">Where InnerTube requests go. `/api` in development.</div>
    </div>
    <input
      class="text"
      bind:value={settings.proxyBase}
      onchange={saveSettings}
      aria-label="Proxy URL"
    />
  </div>
  <div class="row">
    <div>
      <div class="row__label">Connection</div>
      <div class="row__sub">
        {proxyStatus === "ok" ? "Proxy reachable" : proxyStatus === "down" ? "Proxy not reachable" : "Not tested"}
      </div>
    </div>
    <button class="action" onclick={testProxy}>Test</button>
  </div>
</section>

<section>
  <h2>Video and audio</h2>
  <div class="row row--column">
    <div class="row__label">Default video quality</div>
    <div class="segmented wrap">
      {#each qualities as q (q)}
        <button class:on={settings.maxVideoHeight === q} onclick={() => choose("quality", q)}>
          {q}p
        </button>
      {/each}
    </div>
  </div>
  <div class="row">
    <div>
      <div class="row__label">Keep playing in background</div>
      <div class="row__sub">Audio continues when the video is hidden.</div>
    </div>
    <input
      type="checkbox"
      checked={settings.backgroundPlayback}
      onchange={(e) => {
        settings.backgroundPlayback = (e.target as HTMLInputElement).checked;
        saveSettings();
      }}
      aria-label="Background playback"
    />
  </div>
</section>

<section>
  <h2>History</h2>
  <div class="row">
    <div>
      <div class="row__label">Watch history</div>
      <div class="row__sub">{library.history.length} entries</div>
    </div>
    <button
      class="action"
      onclick={async () => {
        await clearHistory();
        notify("Watch history cleared");
      }}
    >
      Clear
    </button>
  </div>
</section>

<section>
  <h2>Downloads</h2>
  <div class="row">
    <div class="row__sub">
      Not available in the browser. pwaPipe plays straight from YouTube's CDN; offline
      downloads would need the File System Access API and proxy bandwidth.
    </div>
  </div>
</section>

<section>
  <h2>Notifications</h2>
  <div class="row">
    <div class="row__sub">
      Background playback appears in the system media notification through the Media
      Session API. Custom notification channels need a native app.
    </div>
  </div>
</section>

<section>
  <h2>Updates</h2>
  <div class="row">
    <div class="row__sub">
      pwaPipe is a web app: it updates when you reload, so there is no in-app updater.
    </div>
  </div>
</section>

<section>
  <h2>Backup and restore</h2>
  <div class="row">
    <div>
      <div class="row__label">Subscriptions</div>
      <div class="row__sub">{library.subs.length} channels</div>
    </div>
    <div class="row__buttons">
      <button class="action" onclick={doExport}>Export</button>
      <label class="action">
        Import
        <input type="file" accept="application/json,.json" onchange={doImport} hidden />
      </label>
    </div>
  </div>
  <div class="row">
    <div class="row__sub">
      Import accepts NewPipe's <code>subscriptions.json</code> export format, so an
      existing NewPipe backup can be restored here.
    </div>
  </div>
</section>

<section id="about">
  <h2>About</h2>
  <div class="row">
    <div>
      <div class="row__label">pwaPipe 0.1.0</div>
      <div class="row__sub">
        A NewPipe-style YouTube client for the browser. Extraction runs in WebAssembly
        (Rust); UI and layouts follow NewPipe v0.29.3.
      </div>
    </div>
  </div>
  <div class="row">
    <div class="row__sub">
      Not affiliated with TeamNewPipe. UI derived from NewPipe (GPL-3.0).
    </div>
    <Icon name="ic_info_outline" />
  </div>
</section>

<style>
  section {
    background: var(--surface);
    margin-bottom: 8px;
    padding-bottom: 4px;
  }
  h2 {
    margin: 0;
    padding: 16px var(--gutter) 8px;
    font-size: 13px;
    font-weight: 500;
    letter-spacing: 0.4px;
    text-transform: uppercase;
    color: var(--brand);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px var(--gutter);
  }
  .row + .row {
    border-top: 1px solid var(--divider);
  }
  .row--column {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }
  .row__label {
    font-size: 14px;
  }
  .row__sub {
    font-size: 12px;
    color: var(--on-surface-2);
    line-height: 17px;
  }
  .row__buttons {
    display: flex;
    gap: 8px;
  }
  .segmented {
    display: flex;
    gap: 6px;
  }
  .segmented.wrap {
    flex-wrap: wrap;
  }
  .segmented button {
    padding: 6px 14px;
    border-radius: 16px;
    border: 1px solid var(--divider);
    font-size: 13px;
    color: var(--on-surface-2);
  }
  .segmented button.on {
    background: var(--brand);
    border-color: var(--brand);
    color: #fff;
  }
  .action {
    padding: 8px 14px;
    border-radius: 4px;
    font-size: 13px;
    font-weight: 500;
    color: var(--brand);
    border: 1px solid var(--divider);
    white-space: nowrap;
  }
  .text {
    width: 140px;
    padding: 8px;
    border-radius: 4px;
    border: 1px solid var(--divider);
    background: var(--bg);
    color: var(--on-surface);
    font-family: inherit;
    font-size: 13px;
  }
  code {
    background: var(--surface-2);
    padding: 1px 4px;
    border-radius: 3px;
  }
</style>
