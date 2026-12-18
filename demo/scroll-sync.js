function pageStarts(text, count) {
  if (count < 2) return [];
  const breaks = /^[ \t]*(?:<!--\s*(?:page\s*break|new\s*page)\s*-->|\\(?:pagebreak|newpage)|<[^>]+\bdata-page-break\b[^>]*>.*)[ \t]*$/gim;
  const starts = [];
  for (const match of text.matchAll(breaks)) {
    let pos = match.index + match[0].length;
    while (pos < text.length && /\s/.test(text[pos])) pos++;
    starts.push(pos);
  }
  return starts.length === count - 1 ? starts : [];
}

function mapOffset(position, fromMax, toMax, count, from, to) {
  if (position <= 0) return 0;
  if (position >= fromMax - 1) return toMax;
  let start = 0, end = fromMax;
  let target = 0, targetEnd = toMax;
  let lo = 0, hi = count;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    const x = from(mid), y = to(mid);
    if (x >= fromMax || y >= toMax) {
      hi = mid;
    } else if (x <= position) {
      start = x;
      target = y;
      lo = mid + 1;
    } else {
      end = x;
      targetEnd = y;
      hi = mid;
    }
  }
  return target + (position - start) / (end - start) * (targetEnd - target);
}

export function connectScroll(view, sheet, pages) {
  const editor = view.scrollDOM;
  let expectedSheetTop;
  let adjustingEditor = false;
  let starts = [];
  let active = false;
  let frame;

  const sourceY = i => view.lineBlockAt(starts[i]).top;
  const pageY = i => pages.children[i + 1].offsetTop;

  function sync(from) {
    if (!active || !editor.clientHeight || !sheet.clientHeight) return;
    const forward = from === editor;
    const to = forward ? sheet : editor;
    const fromMax = from.scrollHeight - from.clientHeight;
    const toMax = to.scrollHeight - to.clientHeight;
    if (fromMax <= 0 || toMax <= 0) return;
    const y = mapOffset(from.scrollTop, fromMax, toMax, starts.length,
      forward ? sourceY : pageY, forward ? pageY : sourceY);
    if (Math.abs(to.scrollTop - y) < 0.5) return;
    to.scrollTop = y;
    if (forward) expectedSheetTop = to.scrollTop;
  }

  function schedule(from) {
    cancelAnimationFrame(frame);
    adjustingEditor = from === sheet;
    let checks = from === sheet ? 2 : 0;
    function align() {
      sync(from);
      if (checks-- > 0) frame = requestAnimationFrame(align);
      else adjustingEditor = false;
    }
    frame = requestAnimationFrame(align);
  }

  sheet.addEventListener("scroll", () => {
    if (active && sheet.scrollTop !== expectedSheetTop) schedule(sheet);
    expectedSheetTop = undefined;
  });
  editor.addEventListener("scroll", () => {
    if (active && !adjustingEditor) schedule(editor);
  });
  for (const event of ["wheel", "pointerdown", "keydown", "touchstart"]) {
    editor.addEventListener(event, () => {
      if (adjustingEditor) cancelAnimationFrame(frame);
      adjustingEditor = false;
    }, { passive: true });
  }

  new ResizeObserver(() => { if (active) schedule(sheet); }).observe(editor);

  return {
    pause() {
      active = false;
      cancelAnimationFrame(frame);
      adjustingEditor = false;
      expectedSheetTop = undefined;
    },
    refresh() {
      starts = pageStarts(view.state.doc.toString(), pages.childElementCount);
      active = true;
      schedule(editor);
    },
  };
}
