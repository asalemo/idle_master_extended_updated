<script>
  import covers from './art/covers.webp'
  import more from './art/more.webp'
  import sky from './art/sky.webp'
  export let game
  export let demo
  export let enabled
  export let wide = false
  export let small = false
  let failed = false
  $: id = game.id
  $: group = id >= 107 && id <= 110
  $: single = id === 111
  $: col = group ? (id - 107) % 2 : id - 101
  $: row = group && id >= 109 ? 1 : 0
  $: src = demo
    ? single
      ? sky
      : group
        ? more
        : covers
    : enabled && Number.isInteger(id) && id > 0
      ? 'https://cdn.cloudflare.steamstatic.com/steam/apps/' +
        id +
        '/' +
        (wide ? 'library_hero' : 'library_600x900') +
        '.jpg'
      : ''
  $: if (src) failed = false
</script>

<span class="art" class:wide class:small aria-hidden="true" style:--tone={(id * 47) % 360}>
  {#if demo && !single}
    <span class="sheet" style:--col={col} style:--row={row}>
      <img alt="" {src} style:width={group ? '200%' : '300%'} />
    </span>
  {:else if src && !failed}
    {#key src}<img
        alt=""
        {src}
        loading={wide ? 'eager' : 'lazy'}
        decoding="async"
        crossorigin="anonymous"
        referrerpolicy="no-referrer"
        on:error={() => (failed = true)}
      />{/key}
  {:else}
    <span class="fallback">{(game.name || String(id)).slice(0, 2).toUpperCase()}</span>
  {/if}
</span>

<style>
  .art {
    display: block;
    position: relative;
    overflow: hidden;
    width: 100%;
    height: 100%;
    background: hsl(var(--tone) 24% 22%);
    isolation: isolate;
  }
  img {
    width: 100%;
    height: 100%;
    display: block;
    object-fit: cover;
  }
  .sheet {
    display: block;
    position: absolute;
    left: -0.5%;
    width: 101%;
    top: 50%;
    aspect-ratio: 2/3;
    transform: translateY(-50%);
  }
  .sheet img {
    height: auto;
    max-width: none;
    position: absolute;
    left: calc(-100% * var(--col));
    top: calc(-100% * var(--row));
  }
  .wide .sheet {
    top: 48%;
  }
  .fallback {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font-size: 2rem;
    font-weight: 650;
    color: hsl(var(--tone) 53% 83%);
    background: linear-gradient(145deg, hsl(var(--tone) 30% 32%), hsl(var(--tone) 32% 14%));
  }
  .small .fallback {
    font-size: 0.875rem;
  }
</style>
