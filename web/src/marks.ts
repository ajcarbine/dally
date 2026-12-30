// Marks for power-ups, which Windfall and Tumble share. They're SVG, drawn from the middle, about 70 across.

/** Pie slices, with gaps between them. */
export const slices = ["#ec7d38", "#f7e261", "#8ae8f0", "#7f97f0", "#c07ad0", "#5fb588"]
  .map((fill, i) => `<path d="M0-5L-15.5-31A34 34 0 0115.5-31z" fill="${fill}" transform="rotate(${i * 60})"/>`)
  .join("");
/** An explosion. */
export const blast = `<path class="mark" transform="scale(2.7) translate(-12 -12)" d="M12 0l2.700 7.200 7-3.200-3.200 7L24 12l-5.500 2.900 3.200 6.800-7-3.200L12 24l-2.700-5.500-7 3.200 3.200-6.800L0 12l5.500-1L2.300 4l7 3.200z"/>`;
/** An arrow both ways across. */
export const sideways = `<path class="mark" d="M-34 0L-14-19V-7H14V-19L34 0 14 19V7H-14V19z"/>`;
