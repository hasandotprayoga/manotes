import type { Component } from "vue";
import type { ChainedCommands, Editor } from "@tiptap/core";
import {
  Code,
  Heading1,
  Heading2,
  Heading3,
  Lightbulb,
  List,
  ListChecks,
  ListCollapse,
  ListOrdered,
  Minus,
  Pilcrow,
  Quote,
} from "@lucide/vue";

export interface BlockType {
  id: string;
  label: string;
  hint: string;
  /** Markdown shortcut shown on the right of the menu. */
  shortcut?: string;
  keywords: string[];
  icon: Component;
  /** Applies the block to the current selection. */
  run: (chain: ChainedCommands) => ChainedCommands;
  isActive?: (editor: Editor) => boolean;
  /** Can be used in "Turn into" (a type the current block can become). */
  convertible: boolean;
}

export const BLOCKS: BlockType[] = [
  {
    id: "text",
    label: "Text",
    hint: "Plain paragraph",
    keywords: ["text", "paragraph", "plain"],
    icon: Pilcrow,
    run: (c) => c.clearNodes().setParagraph(),
    isActive: (e) => e.isActive("paragraph") && !e.isActive("bulletList") && !e.isActive("orderedList") && !e.isActive("taskList"),
    convertible: true,
  },
  {
    id: "h1",
    label: "Heading 1",
    hint: "Big section heading",
    shortcut: "#",
    keywords: ["h1", "heading", "title", "big"],
    icon: Heading1,
    run: (c) => c.clearNodes().setHeading({ level: 1 }),
    isActive: (e) => e.isActive("heading", { level: 1 }),
    convertible: true,
  },
  {
    id: "h2",
    label: "Heading 2",
    hint: "Medium section heading",
    shortcut: "##",
    keywords: ["h2", "heading", "subheading", "medium"],
    icon: Heading2,
    run: (c) => c.clearNodes().setHeading({ level: 2 }),
    isActive: (e) => e.isActive("heading", { level: 2 }),
    convertible: true,
  },
  {
    id: "h3",
    label: "Heading 3",
    hint: "Small section heading",
    shortcut: "###",
    keywords: ["h3", "heading", "small"],
    icon: Heading3,
    run: (c) => c.clearNodes().setHeading({ level: 3 }),
    isActive: (e) => e.isActive("heading", { level: 3 }),
    convertible: true,
  },
  {
    id: "bullet",
    label: "Bulleted list",
    hint: "A simple bulleted list",
    shortcut: "-",
    keywords: ["bullet", "list", "unordered", "ul"],
    icon: List,
    run: (c) => c.clearNodes().toggleBulletList(),
    isActive: (e) => e.isActive("bulletList"),
    convertible: true,
  },
  {
    id: "ordered",
    label: "Numbered list",
    hint: "A list with numbers",
    shortcut: "1.",
    keywords: ["number", "numbered", "ordered", "ol"],
    icon: ListOrdered,
    run: (c) => c.clearNodes().toggleOrderedList(),
    isActive: (e) => e.isActive("orderedList"),
    convertible: true,
  },
  {
    id: "todo",
    label: "To-do list",
    hint: "Track tasks with checkboxes",
    shortcut: "[ ]",
    keywords: ["todo", "task", "checklist", "checkbox"],
    icon: ListChecks,
    run: (c) => c.clearNodes().toggleTaskList(),
    isActive: (e) => e.isActive("taskList"),
    convertible: true,
  },
  {
    id: "toggle",
    label: "Toggle",
    hint: "Content you can show or hide",
    keywords: ["toggle", "details", "collapse", "expand"],
    icon: ListCollapse,
    run: (c) => c.setDetails(),
    isActive: (e) => e.isActive("details"),
    convertible: false,
  },
  {
    id: "quote",
    label: "Quote",
    hint: "Capture a quote",
    shortcut: ">",
    keywords: ["quote", "blockquote", "citation"],
    icon: Quote,
    run: (c) => c.clearNodes().toggleBlockquote(),
    isActive: (e) => e.isActive("blockquote"),
    convertible: true,
  },
  {
    id: "callout",
    label: "Callout",
    hint: "Make important info stand out",
    keywords: ["callout", "info", "tip", "note", "important", "box"],
    icon: Lightbulb,
    run: (c) => c.toggleCallout(),
    isActive: (e) => e.isActive("callout"),
    convertible: true,
  },
  {
    id: "code",
    label: "Code",
    hint: "Code block",
    shortcut: "```",
    keywords: ["code", "snippet", "pre"],
    icon: Code,
    run: (c) => c.clearNodes().toggleCodeBlock(),
    isActive: (e) => e.isActive("codeBlock"),
    convertible: true,
  },
  {
    id: "divider",
    label: "Divider",
    hint: "Separate sections with a line",
    shortcut: "---",
    keywords: ["divider", "hr", "line", "separator"],
    icon: Minus,
    run: (c) => c.setHorizontalRule(),
    convertible: false,
  },
];

export function filterBlocks(query: string): BlockType[] {
  const q = query.trim().toLowerCase();
  if (!q) return BLOCKS;
  return BLOCKS.filter((b) => b.label.toLowerCase().includes(q) || b.keywords.some((k) => k.startsWith(q)));
}
