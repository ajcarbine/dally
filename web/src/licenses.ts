import { icons } from "./icons";

/** Shows the notices that scripts/licenses.mjs gathers when Dally is built. */
export async function renderLicenses(root: HTMLElement) {
  root.innerHTML = `
    <main class="screen game">
      <div class="topbar">
        <a class="btn ghost" href="#/" aria-label="Back to games">${icons.back}</a>
        <h1>Licenses</h1>
      </div>
      <pre class="licenses" tabindex="0"></pre>
    </main>`;
  const text = root.querySelector<HTMLElement>(".licenses")!;
  // So the arrow keys scroll straight away.
  text.focus({ preventScroll: true });
  try {
    const res = await fetch("/licenses.txt");
    if (!res.ok) throw new Error(res.statusText);
    text.textContent = await res.text();
  } catch {
    text.textContent = "The licenses couldn't be loaded.";
  }
}
