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
    label: "Teks",
    hint: "Paragraf biasa",
    keywords: ["text", "paragraf", "biasa", "teks"],
    icon: Pilcrow,
    run: (c) => c.clearNodes().setParagraph(),
    isActive: (e) => e.isActive("paragraph") && !e.isActive("bulletList") && !e.isActive("orderedList") && !e.isActive("taskList"),
    convertible: true,
  },
  {
    id: "h1",
    label: "Judul 1",
    hint: "Judul bagian besar",
    shortcut: "#",
    keywords: ["h1", "heading", "judul", "besar"],
    icon: Heading1,
    run: (c) => c.clearNodes().setHeading({ level: 1 }),
    isActive: (e) => e.isActive("heading", { level: 1 }),
    convertible: true,
  },
  {
    id: "h2",
    label: "Judul 2",
    hint: "Judul bagian sedang",
    shortcut: "##",
    keywords: ["h2", "heading", "judul", "subjudul"],
    icon: Heading2,
    run: (c) => c.clearNodes().setHeading({ level: 2 }),
    isActive: (e) => e.isActive("heading", { level: 2 }),
    convertible: true,
  },
  {
    id: "h3",
    label: "Judul 3",
    hint: "Judul bagian kecil",
    shortcut: "###",
    keywords: ["h3", "heading", "judul", "kecil"],
    icon: Heading3,
    run: (c) => c.clearNodes().setHeading({ level: 3 }),
    isActive: (e) => e.isActive("heading", { level: 3 }),
    convertible: true,
  },
  {
    id: "bullet",
    label: "Daftar",
    hint: "Daftar berpoin sederhana",
    shortcut: "-",
    keywords: ["bullet", "list", "daftar", "poin"],
    icon: List,
    run: (c) => c.clearNodes().toggleBulletList(),
    isActive: (e) => e.isActive("bulletList"),
    convertible: true,
  },
  {
    id: "ordered",
    label: "Daftar bernomor",
    hint: "Daftar dengan urutan angka",
    shortcut: "1.",
    keywords: ["number", "ordered", "nomor", "urut", "angka"],
    icon: ListOrdered,
    run: (c) => c.clearNodes().toggleOrderedList(),
    isActive: (e) => e.isActive("orderedList"),
    convertible: true,
  },
  {
    id: "todo",
    label: "Checklist",
    hint: "Daftar tugas yang bisa dicentang",
    shortcut: "[ ]",
    keywords: ["todo", "task", "checklist", "tugas", "centang"],
    icon: ListChecks,
    run: (c) => c.clearNodes().toggleTaskList(),
    isActive: (e) => e.isActive("taskList"),
    convertible: true,
  },
  {
    id: "toggle",
    label: "Toggle",
    hint: "Isi yang bisa dibuka-tutup",
    keywords: ["toggle", "details", "collapse", "lipat", "buka", "tutup"],
    icon: ListCollapse,
    run: (c) => c.setDetails(),
    isActive: (e) => e.isActive("details"),
    convertible: false,
  },
  {
    id: "quote",
    label: "Kutipan",
    hint: "Tulis kutipan",
    shortcut: ">",
    keywords: ["quote", "blockquote", "kutipan"],
    icon: Quote,
    run: (c) => c.clearNodes().toggleBlockquote(),
    isActive: (e) => e.isActive("blockquote"),
    convertible: true,
  },
  {
    id: "callout",
    label: "Callout",
    hint: "Kotak penanda untuk info penting",
    keywords: ["callout", "info", "tips", "catatan", "penting", "kotak"],
    icon: Lightbulb,
    run: (c) => c.toggleCallout(),
    isActive: (e) => e.isActive("callout"),
    convertible: true,
  },
  {
    id: "code",
    label: "Kode",
    hint: "Blok kode",
    shortcut: "```",
    keywords: ["code", "kode", "program"],
    icon: Code,
    run: (c) => c.clearNodes().toggleCodeBlock(),
    isActive: (e) => e.isActive("codeBlock"),
    convertible: true,
  },
  {
    id: "divider",
    label: "Pembatas",
    hint: "Garis pemisah antar bagian",
    shortcut: "---",
    keywords: ["divider", "hr", "garis", "pembatas", "pemisah"],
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
