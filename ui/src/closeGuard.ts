// Closing the window with unsaved changes asks first: save, discard, or stay.

import { getCurrentWindow } from "@tauri-apps/api/window";

/**
 * Holds every request to close the window until `mayClose` agrees (it asks the user when there are
 * unsaved changes). Returns the function that lets go of the window again.
 */
export async function installCloseGuard(
  mayClose: () => Promise<boolean>,
): Promise<() => void> {
  const win = getCurrentWindow();
  let asking = false;
  return await win.onCloseRequested(async (event) => {
    event.preventDefault();
    if (asking) return; // a second click on the cross while the question is open
    asking = true;
    try {
      if (await mayClose()) await win.destroy();
    } finally {
      asking = false;
    }
  });
}
