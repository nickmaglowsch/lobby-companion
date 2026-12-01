<script lang="ts">
  // Um campo do tema: o controle sai do tipo dele na `SPEC`. O nome é o do JSON, em qualquer idioma.
  import type { Field } from "$lib/theme/schema";
  import { t } from "$lib/i18n/index.svelte";

  let { name, f, value, set }: { name: string; f: Field; value: unknown; set: (v: unknown) => void } = $props();

  const hex = $derived(f.kind === "color" && typeof value === "string" && /^#[0-9a-f]{6}/i.test(value) ? value.slice(0, 7) : "#808080");
  /** A transparência de "#rrggbbaa" fica ao trocar a cor no seletor. */
  const alpha = $derived(typeof value === "string" && /^#[0-9a-f]{8}$/i.test(value) ? value.slice(7) : "");
  const changed = $derived(JSON.stringify(value) !== JSON.stringify(f.def));
  const list = $derived(Array.isArray(value) ? (value as string[]) : []);
  const numberOf = (e: Event) => Number((e.currentTarget as HTMLInputElement).value);

  function shift(i: number, d: number) {
    const out = [...list];
    [out[i], out[i + d]] = [out[i + d], out[i]];
    set(out);
  }
  function setPair(e: Event, i: number) {
    const input = e.currentTarget as HTMLInputElement;
    if (input.value === "") return set(null);
    const out = Array.isArray(value) ? [...(value as number[])] : f.kind === "pos" ? [0.5, 0.5] : [720, 636];
    out[i] = Number(input.value);
    set(out);
  }
</script>

<div class="field" class:changed title={f.doc}>
  <span class="nm">{name}</span>
  {#if f.kind === "color"}
    <span class="color">
      <input type="color" value={hex} aria-label={name} class:none={value === ""} oninput={(e) => set(e.currentTarget.value + alpha)} />
      <input class="txt" value={value as string} placeholder={t("themes.inherit")} aria-label={name} spellcheck="false" onchange={(e) => set(e.currentTarget.value.trim())} />
    </span>
  {:else if f.kind === "number"}
    <span class="range">
      <input type="range" min={f.min} max={f.max} step={f.step} value={value as number} aria-label={name} oninput={(e) => set(numberOf(e))} />
      <input class="n" type="number" min={f.min} max={f.max} step={f.step} value={value as number} aria-label={name} onchange={(e) => set(numberOf(e))} />
    </span>
  {:else if f.kind === "enum"}
    <select value={value as string} aria-label={name} onchange={(e) => set(e.currentTarget.value)}>
      {#each f.options as o (o)}<option value={o}>{o || t("themes.inherit")}</option>{/each}
    </select>
  {:else if f.kind === "bool"}
    <input type="checkbox" checked={value as boolean} aria-label={name} onchange={(e) => set(e.currentTarget.checked)} />
  {:else if f.kind === "order"}
    <span class="order">
      {#each list as o, i (o)}
        <span class="o"><span>{o}</span>
          <button disabled={!i} aria-label="↑" onclick={() => shift(i, -1)}>↑</button><button disabled={i === list.length - 1} aria-label="↓" onclick={() => shift(i, 1)}>↓</button>
          <button disabled={f.required?.includes(o) || list.length < 2} aria-label="✕" onclick={() => set(list.filter((x) => x !== o))}>✕</button></span>
      {/each}
      {#each f.options.filter((o) => !list.includes(o)) as o (o)}<button class="add" onclick={() => set([...list, o])}>+ {o}</button>{/each}
    </span>
  {:else if f.kind === "pos" || f.kind === "size"}
    <span class="pair">
      {#each [0, 1] as i (i)}
        <input type="number" step={f.kind === "pos" ? 0.005 : 10} value={(value as number[] | null)?.[i] ?? ""} placeholder="—" aria-label="{name} {i + 1}" onchange={(e) => setPair(e, i)} />
      {/each}
    </span>
  {:else}
    <input class="wide" value={value as string} aria-label={name} spellcheck="false" onchange={(e) => set(e.currentTarget.value)} />
  {/if}
  <button class="reset" disabled={!changed} title={t("themes.resetField")} aria-label={t("themes.resetField")} onclick={() => set(Array.isArray(f.def) ? [...f.def] : f.def)}>↺</button>
</div>

<style>
  .field { display: grid; grid-template-columns: 92px minmax(0, 1fr) 20px; gap: 6px; align-items: center; min-height: 26px; font-size: 12px; }
  .nm { font-family: Consolas, monospace; font-size: 11px; color: #8d94a1; overflow: hidden; text-overflow: ellipsis; }
  .changed .nm { color: #e8eaf0; font-weight: 600; }
  input, select { font-size: 12px; padding: 2px 5px; min-width: 0; }
  .color, .range, .pair { display: flex; gap: 6px; align-items: center; min-width: 0; }
  input[type="color"] { width: 28px; height: 22px; padding: 1px; flex: none; }
  input[type="color"].none { opacity: 0.35; }
  .txt, .wide { flex: 1; width: 100%; box-sizing: border-box; font-family: Consolas, monospace; font-size: 11px; }
  input[type="range"] { flex: 1; padding: 0; accent-color: #5aa2ff; }
  .n { width: 62px; flex: none; }
  .pair input { width: 76px; }
  input[type="checkbox"] { justify-self: start; }
  .order { display: grid; gap: 2px; }
  .o { display: flex; gap: 2px; align-items: center; }
  .o span { flex: 1; font-family: Consolas, monospace; font-size: 11px; }
  button { padding: 0 5px; font-size: 11px; line-height: 18px; }
  .add { justify-self: start; border-style: dashed; color: #8d94a1; }
  .reset { border: none; background: none; padding: 0; color: #8d94a1; }
  .reset:disabled { visibility: hidden; }
</style>
