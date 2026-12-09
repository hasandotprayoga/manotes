import StarterKit from "@tiptap/starter-kit";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { Placeholder } from "@tiptap/extensions";
import Highlight from "@tiptap/extension-highlight";
import { Details, DetailsContent, DetailsSummary } from "@tiptap/extension-details";
import type { Editor } from "@tiptap/vue-3";
import { Callout } from "./callout";
import { SlashCommand } from "./slash";

/**
 * Shared editor setup. The schema (block types) is identical in the main
 * editor and in stickies, so a note never loses blocks when opened in either.
 *
 * Markdown shortcuts come from the input rules:
 * `# ` heading, `- ` list, `1. ` numbered, `[ ] ` checklist, `> ` quote,
 * `**bold**`, `*italic*`, `~~strike~~`, `` `code` ``, `==highlight==`, ``` code block, `---` divider.
 *
 * `blockEditor` adds the "/" menu and block-editor placeholders.
 */
export function editorExtensions(placeholder: string, opts: { blockEditor?: boolean } = {}) {
  return [
    StarterKit.configure({
      heading: { levels: [1, 2, 3] },
      link: { openOnClick: false, autolink: true, linkOnPaste: true },
      dropcursor: { color: "oklch(0.7 0.15 250)", width: 3 },
    }),
    TaskList,
    TaskItem.configure({ nested: true }),
    Highlight,
    Details.configure({ persist: true, HTMLAttributes: { class: "toggle" } }),
    DetailsSummary,
    DetailsContent,
    Callout,
    Placeholder.configure({
      showOnlyCurrent: true,
      includeChildren: true,
      placeholder: opts.blockEditor
        ? ({ node, pos }) => {
            if (pos === 0) return "Tanpa judul";
            if (node.type.name === "detailsSummary") return "Judul toggle";
            if (node.type.name === "heading") return `Judul ${node.attrs.level}`;
            return "Ketik '/' untuk perintah…";
          }
        : placeholder,
    }),
    ...(opts.blockEditor ? [SlashCommand] : []),
  ];
}

export function plainText(editor: Editor): string {
  return editor.getText({ blockSeparator: "\n" });
}

/** Debounce that can be flushed (e.g. before switching notes). */
export function debounced(fn: () => void | Promise<void>, ms: number) {
  let t: ReturnType<typeof setTimeout> | undefined;
  const run = async () => {
    if (t) clearTimeout(t);
    t = undefined;
    await fn();
  };
  return {
    schedule() {
      if (t) clearTimeout(t);
      t = setTimeout(run, ms);
    },
    async flush() {
      if (t) await run();
    },
    get pending() {
      return t !== undefined;
    },
  };
}
