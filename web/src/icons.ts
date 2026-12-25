// Inline SVG icons (no network, crisp at every tile size).
const svg = (body: string, vb = "0 0 24 24") =>
  `<svg viewBox="${vb}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;

export const icons = {
  back: svg(`<path d="M15 18l-6-6 6-6"/>`),
  undo: svg(`<path d="M9 14L4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 010 11H11"/>`),
  redo: svg(`<path d="M15 14l5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 000 11H13"/>`),
  pencil: svg(`<path d="M4 20l1-4.5L16.5 4a2.1 2.1 0 013 0l.5.5a2.1 2.1 0 010 3L8.5 19z"/><path d="M14.5 6l3.5 3.5"/>`),
  check: svg(`<path d="M5 12.5l4.5 4.5L19 7.5"/>`),
  erase: svg(`<path d="M9 5h11a1 1 0 011 1v12a1 1 0 01-1 1H9l-6-7z"/><path d="M12 9.5l5 5M17 9.5l-5 5"/>`),
  unlink: svg(`<path d="M9.5 7.5l2-2a4.2 4.2 0 016 6l-2 2"/><path d="M14.5 16.5l-2 2a4.2 4.2 0 01-6-6l2-2"/><path d="M4 4l16 16"/>`),
  swap: svg(`<path d="M7 4L3.5 7.5 7 11"/><path d="M3.5 7.5H20"/><path d="M17 13l3.5 3.5L17 20"/><path d="M20.5 16.5H4"/>`),
  across: svg(`<path d="M3 12h18"/><path d="M7.5 7.5L3 12l4.5 4.5"/><path d="M16.5 7.5L21 12l-4.5 4.5"/>`),
  options: svg(`<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>`),
  close: svg(`<path d="M6 6l12 12M18 6L6 18"/>`),
  hint: svg(`<path d="M9 18h6M10 21h4"/><path d="M12 3a6 6 0 00-3.6 10.8c.6.5 1 1.2 1 2V16h5.2v-.2c0-.8.4-1.5 1-2A6 6 0 0012 3z"/>`),
  minus: svg(`<path d="M6 12h12"/>`),
  plus: svg(`<path d="M12 6v12M6 12h12"/>`),
  pin: svg(`<path d="M8.5 3.5h7M9.5 3.5v6L6.5 13v2h11v-2l-3-3.5v-6"/><path d="M12 15v6"/>`),
  refresh: svg(`<path d="M19.5 14.8A8 8 0 1117.7 6.3L20 8.7"/><path d="M20 4v4.7h-4.7"/>`),
  pause: svg(`<path d="M8.5 5v14M15.5 5v14" stroke-width="3"/>`),
  play: svg(`<path d="M8 5.2v13.6L19 12z" fill="currentColor"/>`),
  restart: svg(`<path d="M6 5v14"/><path d="M19 5.5v13L9.5 12z"/>`),
  flagOutline: svg(`<path d="M6 21V4"/><path d="M6 4.5l12 4.5-12 4.5"/>`),
  // Solid glyphs for the board.
  flag: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 21.5V3.5" style="stroke:var(--pole)" stroke-width="2.4" stroke-linecap="round"/><path d="M8 3.6l11.5 4.9L8 13.4z" style="fill:var(--danger)"/><ellipse cx="7" cy="21.4" rx="4" ry="1.3" style="fill:var(--pole)" opacity=".3"/></svg>`,
  mine: `<svg viewBox="0 0 24 24" aria-hidden="true"><g stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M12 1.8v20.4M1.8 12h20.4M4.8 4.8l14.4 14.4M19.2 4.8L4.8 19.2"/></g><circle cx="12" cy="12" r="7" fill="currentColor"/><circle cx="9.6" cy="9.4" r="2" fill="#fff" opacity=".75"/></svg>`,
  mineChip: svg(`<circle cx="12" cy="12" r="6" fill="currentColor" stroke="none"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M18.7 5.3l-2.1 2.1M7.4 16.6l-2.1 2.1"/>`),
};

const suit = (body: string) => `<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">${body}</svg>`;

/** In the Rust core's order: spades, hearts, clubs, diamonds. */
export const suits = [
  suit(`<path d="M12 2.2C17.4 7.2 21 10.6 21 14.2a4.4 4.4 0 01-7.9 2.7c.2 1.9.8 3.3 1.9 4.6H9c1.1-1.3 1.7-2.7 1.9-4.6A4.4 4.4 0 013 14.2c0-3.6 3.6-7 9-12z"/>`),
  suit(`<path d="M12 21.2C5.2 15.6 2.4 12.2 2.4 8.3A5 5 0 0112 6.2a5 5 0 019.6 2.1c0 3.9-2.8 7.3-9.6 12.9z"/>`),
  suit(`<circle cx="12" cy="6.9" r="4.6"/><circle cx="6.9" cy="13.9" r="4.6"/><circle cx="17.1" cy="13.9" r="4.6"/><path d="M10.6 10h2.8c-.3 5 .3 8.7 1.8 11.5H8.8C10.3 18.7 10.9 15 10.6 10z"/>`),
  suit(`<path d="M12 1.8C14.3 5.6 16.7 8.8 19.8 12c-3.1 3.2-5.5 6.4-7.8 10.2C9.7 18.4 7.3 15.2 4.2 12 7.3 8.8 9.7 5.6 12 1.8z"/>`),
];
