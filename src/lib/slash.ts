import { Extension } from "@tiptap/core";
import Suggestion from "@tiptap/suggestion";
import { PluginKey } from "@tiptap/pm/state";
import { VueRenderer } from "@tiptap/vue-3";
import SlashMenu from "../components/SlashMenu.vue";
import { filterBlocks, type BlockType } from "./blocks";

export const slashPluginKey = new PluginKey("slash-command");

/** Typing "/" opens a menu of blocks to insert, like a block editor. */
export const SlashCommand = Extension.create({
  name: "slashCommand",

  addProseMirrorPlugins() {
    return [
      Suggestion<BlockType>({
        editor: this.editor,
        pluginKey: slashPluginKey,
        char: "/",
        placement: "bottom-start",
        offset: { mainAxis: 6 },
        flip: true,
        // Not inside code blocks, where "/" is just a character.
        allow: ({ editor }) => !editor.isActive("codeBlock"),
        items: ({ query }) => filterBlocks(query),
        command: ({ editor, range, props }) => {
          props.run(editor.chain().focus().deleteRange(range)).run();
        },
        render: () => {
          let renderer: VueRenderer | undefined;
          let unmount: (() => void) | undefined;
          return {
            onStart(props) {
              renderer = new VueRenderer(SlashMenu, {
                props: { items: props.items, command: props.command },
                editor: props.editor,
              });
              if (renderer.element) unmount = props.mount(renderer.element as HTMLElement);
            },
            onUpdate(props) {
              renderer?.updateProps({ items: props.items, command: props.command });
            },
            onKeyDown({ event }) {
              if (event.key === "Escape") return false;
              return (renderer?.ref as { onKeyDown?: (e: KeyboardEvent) => boolean } | undefined)?.onKeyDown?.(event) ?? false;
            },
            onExit() {
              unmount?.();
              renderer?.destroy();
              renderer = undefined;
            },
          };
        },
      }),
    ];
  },
});
