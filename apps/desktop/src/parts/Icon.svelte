<script lang="ts" module>
  const paths = {
    capture: 'M4 10.5v3M8 7v10M12 9.5v5M16 4.5v15M20 10v4',
    history: 'M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 0 0 0-17ZM12 7.8V12l3 2',
    settings: 'M4 8h8M18 8h2M4 16h2M12 16h8M12 8a3 3 0 1 0 6 0a3 3 0 1 0-6 0M6 16a3 3 0 1 0 6 0a3 3 0 1 0-6 0',
    browser: 'M4.5 5.5h15a1.5 1.5 0 0 1 1.5 1.5v10a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17V7a1.5 1.5 0 0 1 1.5-1.5ZM3 9.5h18',
    tab: 'M4.5 5.5h15a1.5 1.5 0 0 1 1.5 1.5v10a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17V7a1.5 1.5 0 0 1 1.5-1.5ZM3 9.5h18M6 7.5h4',
    headset: 'M4.5 15v-3a7.5 7.5 0 0 1 15 0v3M4.5 14h2.7v6H6a1.5 1.5 0 0 1-1.5-1.5ZM19.5 14h-2.7v6H18a1.5 1.5 0 0 0 1.5-1.5Z',
    app: 'M6 4.5h12A1.5 1.5 0 0 1 19.5 6v12a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 18V6A1.5 1.5 0 0 1 6 4.5ZM9 10.5v3M12 8.5v7M15 10.5v3',
    file: 'M7.5 3H14l5 5v11.5a1.5 1.5 0 0 1-1.5 1.5h-10A1.5 1.5 0 0 1 6 19.5v-15A1.5 1.5 0 0 1 7.5 3ZM14 3v5h5',
    mic: 'M12 3.5a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0v-5a3 3 0 0 1 3-3ZM5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3',
    trash: 'M5 7h14M10 4h4M7 7l.8 12.2h8.4L17 7M10.5 11v5M13.5 11v5',
    save: 'M12 4v11M7.5 10.5L12 15l4.5-4.5M5 19.5h14',
    edit: 'M14.5 6l3.5 3.5M5 19l.8-3.9L16 4.9a1.6 1.6 0 0 1 2.3 0l.8.8a1.6 1.6 0 0 1 0 2.3L8.9 18.2Z',
    search: 'M11 4a7 7 0 1 0 0 14a7 7 0 0 0 0-14ZM16.2 16.2L20 20',
    back: 'M14.5 6l-6 6 6 6',
    down: 'M6 9.5l6 6 6-6',
    close: 'M6.5 6.5l11 11M17.5 6.5l-11 11',
    music: 'M9 17.5V6l10-2v11.5M9 17.5a2.5 2.5 0 1 1-2.5-2.5A2.5 2.5 0 0 1 9 17.5ZM19 15.5a2.5 2.5 0 1 1-2.5-2.5a2.5 2.5 0 0 1 2.5 2.5Z',
    play: 'M9 6.5v11l8.5-5.5Z',
    silent: 'M4 9.5v5h3.5L12 18.5v-13L7.5 9.5ZM16 9.5l5 5M21 9.5l-5 5',
    grow: 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5',
    next: 'M9.5 6l6 6-6 6',
    pause: 'M8 6v12M16 6v12',
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name, size = 22 }: { name: IconName; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill={name === 'play' ? 'currentColor' : 'none'} stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={paths[name]} /></svg>

<style>
  svg { flex: none; display: block; }
</style>
