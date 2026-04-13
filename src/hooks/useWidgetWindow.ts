import { useEffect, useRef } from "react";
import { LogicalPosition, LogicalSize, currentMonitor, getCurrentWindow, primaryMonitor } from "@tauri-apps/api/window";

const WIDGET_WIDTH = 260;
const COLLAPSED_HEIGHT = 72;
const EXPANDED_HEIGHT = 360;
const EDGE_MARGIN = 16;
const EXPAND_DURATION_MS = 180;

async function monitorWorkArea() {
  return (await currentMonitor()) ?? (await primaryMonitor());
}

async function applyWidgetFrame(height: number) {
  const window = getCurrentWindow();
  const monitor = await monitorWorkArea();
  if (!monitor) {
    return;
  }

  const scale = monitor.scaleFactor;
  const x =
    monitor.workArea.position.x / scale +
    monitor.workArea.size.width / scale -
    WIDGET_WIDTH -
    EDGE_MARGIN;
  const y =
    monitor.workArea.position.y / scale +
    monitor.workArea.size.height / scale -
    height -
    EDGE_MARGIN;

  await window.setSize(new LogicalSize(WIDGET_WIDTH, height));
  await window.setPosition(new LogicalPosition(x, y));
}

export function useWidgetWindow(expanded: boolean) {
  const initializedRef = useRef(false);
  const currentHeightRef = useRef(COLLAPSED_HEIGHT);
  const animationFrameRef = useRef<number | null>(null);

  useEffect(() => {
    let isMounted = true;
    let detachScaleListener: (() => void) | undefined;

    async function initializeWindow() {
      const window = getCurrentWindow();

      try {
        await window.setAlwaysOnTop(true);
        await window.setResizable(false);
        await window.setSkipTaskbar(true);
        await window.setShadow(false);
        await window.setSizeConstraints({
          minWidth: WIDGET_WIDTH,
          maxWidth: WIDGET_WIDTH,
          minHeight: COLLAPSED_HEIGHT,
          maxHeight: EXPANDED_HEIGHT
        });
      } catch {
        // Ignore unsupported window features outside the Tauri shell.
      }

      await applyWidgetFrame(currentHeightRef.current);

      if (isMounted && !initializedRef.current) {
        try {
          await window.show();
        } catch {
          // Ignore preview/browser environments.
        }
        initializedRef.current = true;
      }

      try {
        detachScaleListener = await window.onScaleChanged(() => {
          void applyWidgetFrame(currentHeightRef.current);
        });
      } catch {
        detachScaleListener = undefined;
      }
    }

    void initializeWindow();

    return () => {
      isMounted = false;
      if (animationFrameRef.current !== null) {
        cancelAnimationFrame(animationFrameRef.current);
      }
      detachScaleListener?.();
    };
  }, []);

  useEffect(() => {
    if (!initializedRef.current) {
      currentHeightRef.current = expanded ? EXPANDED_HEIGHT : COLLAPSED_HEIGHT;
      return;
    }

    const startHeight = currentHeightRef.current;
    const targetHeight = expanded ? EXPANDED_HEIGHT : COLLAPSED_HEIGHT;

    if (startHeight === targetHeight) {
      return;
    }

    if (animationFrameRef.current !== null) {
      cancelAnimationFrame(animationFrameRef.current);
    }

    const startedAt = performance.now();

    const tick = (now: number) => {
      const progress = Math.min((now - startedAt) / EXPAND_DURATION_MS, 1);
      const eased = 1 - Math.pow(1 - progress, 3);
      const nextHeight = Math.round(startHeight + (targetHeight - startHeight) * eased);
      currentHeightRef.current = nextHeight;
      void applyWidgetFrame(nextHeight);

      if (progress < 1) {
        animationFrameRef.current = requestAnimationFrame(tick);
      } else {
        animationFrameRef.current = null;
        currentHeightRef.current = targetHeight;
        void applyWidgetFrame(targetHeight);
      }
    };

    animationFrameRef.current = requestAnimationFrame(tick);
  }, [expanded]);
}
