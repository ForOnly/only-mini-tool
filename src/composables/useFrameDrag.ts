import { onBeforeUnmount, onDeactivated } from "vue";

/** 同一帧只交付最后一次位移，松开或切走页面时同步落下终值。 */
export function useFrameDrag() {
  let stop: (() => void) | undefined;
  onBeforeUnmount(() => stop?.());
  onDeactivated(() => stop?.());

  return (event: PointerEvent, move: (dx: number, dy: number) => void, finish?: () => void) => {
    if (stop || event.button !== 0 || !event.isPrimary) return;
    const target = event.currentTarget as HTMLElement;
    const { pointerId, clientX, clientY } = event;
    target.setPointerCapture(pointerId);
    let frame = 0;
    let dx = 0;
    let dy = 0;

    function apply() {
      frame = 0;
      move(dx, dy);
    }

    function update(e: PointerEvent) {
      if (e.pointerId !== pointerId) return;
      dx = e.clientX - clientX;
      dy = e.clientY - clientY;
      frame ||= requestAnimationFrame(apply);
    }

    function end(e?: PointerEvent) {
      if (!stop || (e && e.pointerId !== pointerId)) return;
      stop = undefined;
      target.removeEventListener("pointermove", update);
      target.removeEventListener("pointerup", end);
      target.removeEventListener("pointercancel", end);
      target.removeEventListener("lostpointercapture", end);
      if (target.hasPointerCapture(pointerId)) target.releasePointerCapture(pointerId);
      if (frame) {
        cancelAnimationFrame(frame);
        apply();
      }
      finish?.();
    }

    stop = end;
    target.addEventListener("pointermove", update);
    target.addEventListener("pointerup", end);
    target.addEventListener("pointercancel", end);
    target.addEventListener("lostpointercapture", end);
  };
}
