import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type StickyColor = "yellow" | "pink" | "blue" | "green" | "purple" | "orange";
export const STICKY_COLORS: StickyColor[] = ["yellow", "pink", "blue", "green", "purple", "orange"];

export interface Folder {
  id: string;
  name: string;
  noteCount: number;
}

export interface NoteSummary {
  id: string;
  folderId: string | null;
  title: string;
  snippet: string;
  pinned: boolean;
  sticky: boolean;
  stickyColor: StickyColor;
  updatedAt: number;
  /** Private (encrypted) note. Title/snippet are empty while the vault is locked. */
  locked: boolean;
}

export interface Note {
  id: string;
  folderId: string | null;
  title: string;
  content: string;
  pinned: boolean;
  sticky: boolean;
  stickyColor: StickyColor;
  createdAt: number;
  updatedAt: number;
  locked: boolean;
}

export interface VaultStatus {
  /** Private notes are set up on this Mac. */
  exists: boolean;
  unlocked: boolean;
  hasPin: boolean;
  /** Touch ID is set up; otherwise the system prompt asks for the Mac password. */
  biometricsAvailable: boolean;
}

/** "all", "stickies", or a folder id. */
export type Scope = string;

export interface NoteChanged {
  id: string;
  origin: string;
  deleted: boolean;
}

export const api = {
  listNotes: (scope: Scope, query?: string) => invoke<NoteSummary[]>("list_notes", { scope, query: query || null }),
  getNote: (id: string) => invoke<Note | null>("get_note", { id }),
  createNote: (folderId: string | null) => invoke<Note>("create_note", { folderId }),
  updateNote: (id: string, title: string, content: string, plain: string) =>
    invoke<NoteSummary | null>("update_note", { id, title, content, plain }),
  deleteNote: (id: string) => invoke<void>("delete_note", { id }),
  /** Deletes the note if it has no text (not private, not a sticky). */
  discardIfEmpty: (id: string) => invoke<boolean>("discard_if_empty", { id }),
  purgeEmptyNotes: () => invoke<number>("purge_empty_notes"),
  setPinned: (id: string, pinned: boolean) => invoke<void>("set_pinned", { id, pinned }),
  moveNote: (id: string, folderId: string | null) => invoke<void>("move_note", { id, folderId }),

  setSticky: (id: string, sticky: boolean) => invoke<void>("set_sticky", { id, sticky }),
  newSticky: () => invoke<string>("new_sticky"),
  setStickyColor: (id: string, color: StickyColor) => invoke<void>("set_sticky_color", { id, color }),
  showMain: (noteId?: string) => invoke<void>("show_main", { noteId: noteId ?? null }),

  vaultStatus: () => invoke<VaultStatus>("vault_status"),
  setupVault: (pin: string | null) => invoke<void>("setup_vault", { pin }),
  /** Touch ID or the Mac password. false = the user cancelled. */
  unlockVaultSystem: () => invoke<boolean>("unlock_vault_system"),
  unlockVaultPin: (pin: string) => invoke<void>("unlock_vault_pin", { pin }),
  lockVault: () => invoke<void>("lock_vault"),
  setVaultPin: (pin: string | null) => invoke<void>("set_vault_pin", { pin }),
  setNotePrivate: (id: string, isPrivate: boolean) => invoke<void>("set_note_private", { id, private: isPrivate }),

  listFolders: () => invoke<Folder[]>("list_folders"),
  createFolder: (name: string) => invoke<string>("create_folder", { name }),
  renameFolder: (id: string, name: string) => invoke<void>("rename_folder", { id, name }),
  deleteFolder: (id: string) => invoke<void>("delete_folder", { id }),
};

export const onNoteChanged = (cb: (e: NoteChanged) => void): Promise<UnlistenFn> =>
  listen<NoteChanged>("note-changed", (e) => cb(e.payload));
export const onFoldersChanged = (cb: () => void): Promise<UnlistenFn> => listen("folders-changed", () => cb());
export const onVaultChanged = (cb: (unlocked: boolean) => void): Promise<UnlistenFn> =>
  listen<{ unlocked: boolean }>("vault-changed", (e) => cb(e.payload.unlocked));
/** Commands chosen from the app menu or the menu bar icon. */
export const onMenuAction = (cb: (action: string) => void): Promise<UnlistenFn> =>
  listen<string>("menu-action", (e) => cb(e.payload));
export const onOpenNote = (cb: (id: string) => void): Promise<UnlistenFn> =>
  listen<string>("open-note", (e) => cb(e.payload));

/** Title is the first non-empty line of the note. */
export function deriveTitle(plain: string): string {
  const line = plain.split("\n").find((l) => l.trim().length > 0) ?? "";
  return line.trim().slice(0, 120);
}

export function formatDate(ms: number): string {
  const d = new Date(ms);
  const now = new Date();
  const sameDay = d.toDateString() === now.toDateString();
  if (sameDay) return d.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (d.toDateString() === yesterday.toDateString()) return "Yesterday";
  const sameYear = d.getFullYear() === now.getFullYear();
  return d.toLocaleDateString("en-US", { day: "numeric", month: "short", year: sameYear ? undefined : "numeric" });
}
