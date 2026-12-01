<script lang="ts">
  // Erro, aviso, "buscando" e erro de importação numa linha (texto completo no tooltip).
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  const items = $derived(
    [
      app.snap?.error ? { kind: "bad", text: app.snap.error } : null,
      app.importError ? { kind: "bad", text: app.importError } : null,
      app.pickError ? { kind: "bad", text: app.pickError } : null,
      app.banError ? { kind: "bad", text: app.banError } : null,
      app.snap?.canBan ? { kind: "turn", text: t("notices.banTurn") } : null,
      app.snap?.warning ? { kind: "warn", text: app.snap.warning } : null,
      app.snap?.borderlessSwitched ? { kind: "warn", text: t("notices.borderless") } : null,
      app.mode === "other" ? { kind: "warn", text: t("mode.other") } : null,
      app.snap?.loading ? { kind: "info", text: t("notices.loading") } : null,
    ].filter((x): x is { kind: string; text: string } => !!x),
  );
</script>

<!-- Sempre presente (mesmo vazio): os layouts reservam uma linha da grade para ele. -->
<div class="notices" data-ui="notice">
  {#each items as n, i (i)}<p class={n.kind} title={n.text}>{n.text}</p>{/each}
</div>

<style>
  .notices { display: grid; gap: 2px; }
  p { margin: 0; padding: 3px 12px; font-size: calc(12px * var(--fs)); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; background: var(--panel-2); }
  .bad { color: var(--bad); }
  .warn { color: var(--warn); }
  .info { color: var(--muted); }
  .turn { color: var(--gold); }
</style>
