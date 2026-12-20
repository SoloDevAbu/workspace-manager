import { invoke, isTauri } from "@tauri-apps/api/core";

export async function health() {
  if (!isTauri()) return "Browser preview";
  const [platform, smoke] = await invoke<[string, boolean]>("health");
  if (smoke) {
    requestAnimationFrame(() => {
      document.querySelector<HTMLButtonElement>("#settings")?.click();
      requestAnimationFrame(() => {
        if (
          document.querySelector("h1")?.textContent === "Settings" &&
          document
            .querySelector("[role=status]")
            ?.textContent?.includes("Ready")
        )
          void invoke("smoke_complete");
      });
    });
  }
  return "Ready · " + platform;
}
