import { EditorState } from "@codemirror/state";
import { EditorView, keymap, lineNumbers, placeholder } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { markdown } from "@codemirror/lang-markdown";
import { html } from "@codemirror/lang-html";
import { tags } from "@lezer/highlight";

export { connectScroll } from "./scroll-sync.js";

const highlight = HighlightStyle.define([
  { tag: [tags.heading, tags.tagName], class: "syntax-heading" },
  { tag: [tags.processingInstruction, tags.angleBracket], class: "syntax-mark" },
  { tag: [tags.monospace, tags.url, tags.string], class: "syntax-code" },
  { tag: tags.strong, fontWeight: "bold" },
  { tag: [tags.emphasis, tags.quote], fontStyle: "italic" },
]);

export function createEditor(parent, onChange) {
  const view = new EditorView({ parent });
  const docs = new Map();
  let current;
  function load(format, text) {
    if (current) docs.set(current, view.state);
    current = format;
    const saved = docs.get(format);
    view.setState(saved?.doc.toString() === text ? saved : EditorState.create({
      doc: text,
      extensions: [
        history(), keymap.of([...defaultKeymap, ...historyKeymap]),
        lineNumbers(), EditorView.lineWrapping, syntaxHighlighting(highlight),
        format === "markdown" ? markdown() : html(),
        placeholder("Paste or type " + (format === "markdown" ? "Markdown" : "HTML") + " here…"),
        EditorView.contentAttributes.of({ "aria-label": "Source text", spellcheck: "false" }),
        EditorView.updateListener.of(update => {
          if (update.docChanged) onChange(update.state.doc.toString());
        }),
      ],
    }));
  }

  function replace(text) {
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: text },
      selection: { anchor: 0 },
      scrollIntoView: true,
    });
    view.focus();
  }

  return { load, replace, view };
}
