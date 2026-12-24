<script lang="ts">
  // The five stars of the AstroCord "A". The lines appear once an account is found.
  let { joined }: { joined: boolean } = $props();
</script>

<svg viewBox="0 0 240 240" aria-hidden="true" class={{ joined }}>
  <path pathLength="1" d="M40 208 74 136 124 28" />
  <path pathLength="1" d="M124 28 170 128 204 200" />
  <path pathLength="1" d="M74 136 170 128" />
  <circle cx="124" cy="28" r="6" />
  <circle cx="74" cy="136" r="3.5" />
  <circle cx="170" cy="128" r="4.5" />
  <circle cx="40" cy="208" r="5" />
  <circle cx="204" cy="200" r="3" />
</svg>

<style>
  svg {
    display: block;
    width: 100%;
  }

  circle {
    fill: var(--star);
    /* Small sizes set --bold to stay visible. */
    stroke: var(--star);
    stroke-width: var(--bold, 0);
  }

  path {
    fill: none;
    stroke: var(--muted);
    stroke-width: var(--bold, 1);
    stroke-dasharray: 1;
    stroke-dashoffset: 1;
    opacity: 0;
  }

  .joined path {
    stroke-dashoffset: 0;
    opacity: 1;
    transition: stroke-dashoffset 600ms var(--ease);
  }

  @media (prefers-reduced-motion: reduce) {
    .joined path {
      transition: none;
    }
  }
</style>
