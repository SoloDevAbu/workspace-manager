// React ref cleanup runs before the dialog leaves the DOM, while the browser
// can still return focus to the opener (including in a parent dialog).
export function showModal(dialog: HTMLDialogElement | null) {
  if (!dialog) return;
  dialog.showModal();
  dialog.querySelector<HTMLElement>("[data-initial]")?.focus();
  return () => dialog.close();
}
