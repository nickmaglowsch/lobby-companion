<script lang="ts">
  // Ícones de linha do menu e da barra (herdam a cor do texto).
  let { name, size = 16 }: { name: string; size?: number } = $props();
  const PATHS: Record<string, string> = {
    home: "M3 11 12 4l9 7M5 10v10h5v-6h4v6h5V10",
    tiers: "M4 6h16M4 12h11M4 18h6",
    progress: "M12 3 14.6 8.3 20.5 9.2 16.2 13.3 17.2 19.2 12 16.4 6.8 19.2 7.8 13.3 3.5 9.2 9.4 8.3Z",
    live: "M14.5 14.5 21 21m0-4-4 4M3 3l9.5 9.5M3 3h4l7 7M3 3v4l7 7m-1.5.5L3 21m0-4 4 4M21 3h-4l-3.5 3.5M21 3v4l-3.5 3.5",
    match: "M4 20V10m6 10V4m6 16v-8m4 8H2",
    themes: "M12 3a9 9 0 1 0 0 18c1.7 0 2-1 1.500-2.200-.7-1.600.2-2.800 1.800-2.800H18a3 3 0 0 0 3-3.500C20.500 7 16.700 3 12 3ZM7.500 11h.01M10 7.500h.01M14.500 7.500h.01M17 11h.01",
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={PATHS[name] ?? ""} /></svg>

<style>
  svg { flex: none; display: block; }
</style>
