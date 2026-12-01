<script lang="ts">
  // Símbolos simples dos objetivos no placar (desenho nosso).
  let { kind, size = 14 }: { kind: string; size?: number } = $props();
  const PATHS: Record<string, string> = {
    tower: "M5 2h1.6v1.6h1V2h1.2v1.6h1V2H11v3.6L9.8 7l.7 6H5.5l.7-6L5 5.600z",
    dragon: "M2 4.500l3.200 1.200L8 2.200l2.800 3.500L14 4.500l-1.600 5L8 14l-4.400-4.500zM6 8l1.200 1.400L6.600 10zM10 8L8.800 9.400l.6.6z",
    baron: "M8 1.500l1.600 3 3.200-1.300-.9 3.300 2.300 2-3 .8L8 14.500 4.800 9.300l-3-.8 2.300-2-.9-3.300 3.200 1.300zM8 7a1.300 1.300 0 100 2.600A1.300 1.300 0 008 7z",
    herald: "M2 8c2-3.600 4-4.800 6-4.800S12 4.400 14 8c-2 3.600-4 4.800-6 4.800S4 11.600 2 8zm6-2.400a2.400 2.400 0 100 4.800 2.400 2.400 0 000-4.800z",
    grubs: "M3 11c-.8-2.600.6-5 3-5.400C7 3.400 9.800 2.800 11.400 4.200c1.800.2 2.600 2.200 1.600 3.600.6 2-.8 4-3 4.200-2 1.400-5.600 1.200-7-1zM7 8a.9.9 0 100 1.800A.9.9 0 007 8zm3-1.600a.9.9 0 100 1.800.9.9 0 000-1.800z",
  };
</script>

<svg viewBox="0 0 16 16" width={size} height={size} aria-hidden="true"><path fill="currentColor" fill-rule="evenodd" d={PATHS[kind] ?? PATHS.dragon} /></svg>

<style>
  svg { display: inline-block; vertical-align: -2px; flex: none; }
</style>
