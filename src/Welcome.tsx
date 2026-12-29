import { Badge } from "./Badge";
import type { Draft } from "./model";
import "./welcome.css";

const templates: [string, string, Draft["icon"], Draft["color"]][] = [
  ["Development", "Code, terminal and documentation", "Code", "Blue"],
  ["Content Creation", "Drafts, media and design files", "Palette", "Violet"],
  ["Study", "Notes, readings and references", "Book", "Teal"],
  ["Personal", "Calendar, playlists and projects", "Music", "Amber"],
];

export default function Welcome({
  native,
  finish,
}: {
  native: boolean;
  finish: (action?: "capture" | "settings" | "create" | Draft) => void;
}) {
  return (
    <section className="welcome" aria-label="Getting started">
      <header>
        <h2>Set up a workspace</h2>
        <button onClick={() => finish()}>Skip guide</button>
      </header>
      <div className="intro">
        <svg viewBox="0 0 204 122" aria-hidden="true">
          <rect width="204" height="122" rx="10" fill="var(--wash)" />
          <rect x="8" y="8" width="108" height="106" rx="5" fill="#2559db" />
          <path
            d="M18 19h1m6 0h1m6 0h1M21 41h34m-21 11h37M34 63h54M21 74h20"
            stroke="white"
            strokeWidth="4"
            strokeLinecap="round"
          />
          <rect x="122" y="8" width="74" height="58" rx="5" fill="var(--bg)" />
          <path
            d="M132 20h24m-24 10h54m-54 8h48m-48 8h32"
            stroke="var(--accent)"
            strokeWidth="3"
          />
          <rect x="122" y="72" width="74" height="42" rx="5" fill="#9ebeff" />
          <path
            d="m104 82 9 28 5-11 12-5Z"
            fill="var(--ink)"
            stroke="var(--bg)"
            strokeLinejoin="round"
          />
        </svg>
        <div>
          <p>
            Save the apps and window positions you use together. Restore them in
            one step when you return to a project.
          </p>
          {native ? (
            <button className="primary" onClick={() => finish("capture")}>
              Capture a layout
            </button>
          ) : (
            <small>Capture and restore are available in the desktop app.</small>
          )}
        </div>
      </div>
      <h3>Start from a template</h3>
      <p>Choose an editable starting point. Add your own apps later.</p>
      <div className="templates">
        {templates.map(([name, description, icon, color]) => (
          <button
            key={name}
            onClick={() =>
              finish({ name, description, icon, color, favorite: false })
            }
          >
            <Badge item={{ icon, color }} />
            <span>
              {name}
              <small>{description}</small>
            </span>
          </button>
        ))}
      </div>
      <details>
        <summary>Restore &amp; shortcuts</summary>
        <p>
          On the desktop, arrange your windows and choose Capture. Select the
          windows to save, then review the layout. On macOS, allow Accessibility
          from Running Apps to move and resize windows.
        </p>
        <p>
          Choose Restore on a saved workspace to put its windows back. Review
          launch requests before opening apps or files. Save documents
          separately.
        </p>
        <p>
          In Settings, select Quick switcher under Global shortcuts and choose
          Record. Press two modifiers and a letter. To keep shortcuts available
          after closing the window, enable the tray or menu bar option.
        </p>
        {native && (
          <button onClick={() => finish("settings")}>Set up shortcuts</button>
        )}
      </details>
    </section>
  );
}
