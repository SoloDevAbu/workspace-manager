import { useEffect, useState } from "react";
import {
  LayoutGrid,
  Settings,
  PanelsTopLeft,
  Monitor,
  Sun,
  Moon,
  Layers3,
  HardDrive,
} from "lucide-react";
import { health } from "./native";

function Dashboard() {
  return (
    <>
      <h1>Workspaces</h1>
      <p>Your saved desktop layouts, all in one place.</p>
      <section className="empty">
        <div className="art" aria-hidden>
          <PanelsTopLeft size={74} strokeWidth={1.25} />
        </div>
        <h2>No workspaces yet</h2>
        <p>Saved apps, tabs and window layouts will appear here.</p>
      </section>
    </>
  );
}

function Preferences() {
  const [theme, setTheme] = useState(
    document.documentElement.dataset.theme ?? "System",
  );
  return (
    <>
      <h1>Settings</h1>
      <p>Personalize this session.</p>
      <section className="options">
        <h2>Appearance</h2>
        <div>
          {(
            [
              ["System", Monitor],
              ["Light", Sun],
              ["Dark", Moon],
            ] as const
          ).map(([name, Icon]) => (
            <button
              key={name}
              aria-pressed={theme === name}
              onClick={() => {
                document.documentElement.dataset.theme = name;
                setTheme(name);
              }}
            >
              <Icon />
              {name}
            </button>
          ))}
        </div>
      </section>
    </>
  );
}

export function App() {
  const [settings, setSettings] = useState(false);
  const [status, setStatus] = useState("Starting…");
  useEffect(() => {
    health().then(setStatus, () => setStatus("Local storage unavailable"));
  }, []);
  return (
    <>
      <aside>
        <header>
          <Layers3 />
          Workspace Manager
        </header>
        <nav aria-label="Main">
          <button
            aria-current={!settings ? "page" : undefined}
            onClick={() => setSettings(false)}
          >
            <LayoutGrid />
            Workspaces
          </button>
          <button
            id="settings"
            aria-current={settings ? "page" : undefined}
            onClick={() => setSettings(true)}
          >
            <Settings />
            Settings
          </button>
        </nav>
        <small role="status">
          <HardDrive />
          {status}
        </small>
      </aside>
      <main>{settings ? <Preferences /> : <Dashboard />}</main>
    </>
  );
}
