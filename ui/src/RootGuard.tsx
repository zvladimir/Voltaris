import { Component, type ErrorInfo, type ReactNode } from "react";
import i18n from "./i18n";
import { log } from "./diag";

/**
 * Last line of defence: a crash while drawing would leave a blank white window. This shows what
 * went wrong (and writes it to the interface log) instead, with a button to draw the window again.
 */
export default class RootGuard extends Component<
  { children: ReactNode },
  { error: Error | null }
> {
  state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    try {
      log("render-crash", {
        message: error.message,
        stack: (error.stack ?? "").slice(0, 600),
        component: (info.componentStack ?? "").slice(0, 600),
        size: `${window.innerWidth}x${window.innerHeight}`,
      });
    } catch {
      // the log must never make it worse
    }
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div role="alert" style={{ padding: 24, font: "14px system-ui", color: "#222" }}>
        <h2>{i18n.t("crash.title")}</h2>
        <pre style={{ whiteSpace: "pre-wrap" }}>
          {error.message}
          {"\n"}
          {(error.stack ?? "").slice(0, 800)}
        </pre>
        <button onClick={() => this.setState({ error: null })}>
          {i18n.t("crash.retry")}
        </button>
      </div>
    );
  }
}
