<script lang="ts">
  // Cópia do histórico (issue 106; `backup.rs`): nuvem pela conta Riot, pasta sincronizada e arquivo.
  // A chave da nuvem nunca passa pela janela: aqui só o estado e os botões.
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { BackupProblem, BackupStatus } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import SettingsRow from "./SettingsRow.svelte";

  let status = $state<BackupStatus | null>(null);
  /** Botão em andamento (um por vez). */
  let busy = $state<"now" | "forget" | "folder" | "export" | "import" | null>(null);
  let confirmForget = $state(false);
  /** Resultado do último exportar/importar (ou o erro). */
  let fileNote = $state("");
  let fileBad = $state("");
  let cloudBad = $state("");

  const PROBLEMS: BackupProblem[] = ["noClient", "noAccount", "keyRefused", "network", "server", "unreadable", "newer", "folder", "noKey", "tooSoon"];
  /** Erro de fora da cópia (diálogo, gravar as configurações) vira o de pasta/arquivo. */
  const err = (e: unknown) => t(`backup.err.${PROBLEMS.includes(e as BackupProblem) ? (e as BackupProblem) : "folder"}`);
  const time = (ms: number) => new Date(ms).toLocaleTimeString(document.documentElement.lang || undefined, { hour: "2-digit", minute: "2-digit" });

  async function refresh() {
    status = await api.backupStatus().catch(() => status);
  }
  onMount(() => {
    refresh();
    const off = api.onBackup(refresh);
    return () => off.then((f) => f());
  });

  /** Uma ação de cada vez; erro vira a linha vermelha do bloco. */
  async function run(which: NonNullable<typeof busy>, f: () => Promise<void>, bad: (m: string) => void) {
    if (busy) return;
    busy = which;
    bad("");
    try {
      await f();
    } catch (e) {
      bad(err(e));
    } finally {
      busy = null;
      refresh();
    }
  }

  const backupNow = () => run("now", async () => { status = await api.backupNow(); }, (m) => (cloudBad = m));
  const forget = () =>
    run("forget", async () => {
      confirmForget = false;
      const s = await api.backupForgetCloud();
      if (app.settings) app.settings.cloudBackup = s.cloudBackup;
    }, (m) => (cloudBad = m));
  const chooseFolder = () =>
    run("folder", async () => {
      const s = await api.backupChooseFolder();
      if (s && app.settings) app.settings.backupDir = s.backupDir;
    }, () => {});
  const clearFolder = () =>
    run("folder", async () => {
      const s = await api.backupClearFolder();
      if (app.settings) app.settings.backupDir = s.backupDir;
    }, () => {});
  const exportFile = () =>
    run("export", async () => {
      fileNote = "";
      if (await api.backupExport()) fileNote = t("backup.exported");
    }, (m) => (fileBad = m));
  const importFile = () =>
    run("import", async () => {
      fileNote = "";
      const n = await api.backupImport();
      if (n !== null) fileNote = t("backup.imported", { n });
    }, (m) => (fileBad = m));

  const cloudNote = $derived(
    !app.settings?.cloudBackup || !status ? "" : status.cloudError ? "" : status.cloudAt ? t("backup.at", { time: time(status.cloudAt) }) : t("backup.never"),
  );
  const folderNote = $derived(
    !status ? "" : app.settings?.backupDir ? (status.folderAt ? t("backup.at", { time: time(status.folderAt) }) : "") : status.suggested ? t("backup.suggested", { path: status.suggested }) : "",
  );
</script>

{#if app.settings}
  {@const settings = app.settings}
  <div class="group" data-ui="backup-cloud">
    <SettingsRow title={t("backup.cloud")} desc={t("backup.cloudHint")} note={cloudNote}
      bad={settings.cloudBackup ? cloudBad || (status?.cloudError ? err(status.cloudError) : "") : ""} bind:checked={settings.cloudBackup} />
    {#if settings.cloudBackup}
      <div class="actions" data-ui="settings-row">
        <button disabled={!!busy} onclick={backupNow}>{busy === "now" ? "…" : t("backup.now")}</button>
        {#if confirmForget}
          <button class="danger" disabled={!!busy} onclick={forget}>{t("backup.forgetConfirm")}</button>
          <button onclick={() => (confirmForget = false)}>{t("parts.no")}</button>
        {:else}
          <button disabled={!!busy} onclick={() => (confirmForget = true)}>{t("backup.forget")}</button>
        {/if}
      </div>
    {/if}
  </div>
  <div class="group" data-ui="backup-folder">
    <SettingsRow title={t("backup.folder")} desc={settings.backupDir || t("backup.folderHint")} note={folderNote}
      bad={settings.backupDir && status?.folderError ? err(status.folderError) : ""}>
      <button disabled={!!busy} onclick={chooseFolder}>{t(settings.backupDir ? "backup.change" : "backup.choose")}</button>
      {#if settings.backupDir}<button disabled={!!busy} onclick={clearFolder}>{t("backup.stop")}</button>{/if}
    </SettingsRow>
  </div>
  <div class="group" data-ui="backup-file">
    <SettingsRow title={t("backup.file")} desc={t("backup.fileHint")} note={fileNote} bad={fileBad}>
      <button disabled={!!busy} onclick={exportFile}>{t("backup.export")}</button>
      <button disabled={!!busy} onclick={importFile}>{t("backup.import")}</button>
    </SettingsRow>
  </div>
{/if}

<style>
  .group { background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); overflow: hidden; }
  button { font-size: var(--t-sm); white-space: nowrap; }
  .actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; padding: 8px 14px; border-top: 1px solid var(--line); }
  .danger { color: var(--bad); border-color: var(--bad); }
</style>
