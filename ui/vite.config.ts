import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// The UI can also be served alone for layout work (`deno task dev` or `npm run dev`, port 1420).
// The desktop application embeds the built `dist` (see src-tauri/build.rs).
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { outDir: "dist", emptyOutDir: true },
});
