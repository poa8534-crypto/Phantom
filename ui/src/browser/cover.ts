// The browser panel is a native view drawn above the whole interface, so anything the interface
// floats over it (menus, dialogs, notices) must hide it. These are the rules for when.

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Whether two boxes share any area. A box with no area covers nothing. */
export function overlaps(a: Box, b: Box): boolean {
  if (a.right <= a.left || a.bottom <= a.top || b.right <= b.left || b.bottom <= b.top) return false;
  return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
}

/** Whether something floats over `holder`: anything marked `data-covers`, or whatever else is on top of it. */
export function covered(holder: HTMLElement): boolean {
  const box = holder.getBoundingClientRect();
  for (const element of document.querySelectorAll('[data-covers]')) {
    if (overlaps(box, element.getBoundingClientRect())) return true;
  }
  for (const x of [0.04, 0.5, 0.96]) {
    for (const y of [0.04, 0.5, 0.96]) {
      const hit = document.elementFromPoint(box.left + box.width * x, box.top + box.height * y);
      if (hit && !holder.contains(hit)) return true;
    }
  }
  return false;
}
