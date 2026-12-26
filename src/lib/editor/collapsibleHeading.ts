import Heading from '@tiptap/extension-heading';
import { Plugin, PluginKey } from '@tiptap/pm/state';
import { Decoration, DecorationSet } from '@tiptap/pm/view';

const collapsiblePluginKey = new PluginKey('slateCollapsibleHeading');

/**
 * Apple Notes–style Collapsible Headings (H1–H3) for TipTap.
 * Clicking a heading's dot-chevron toggles `collapsed` and hides all following
 * sibling blocks until the next heading of equal or higher level.
 */
export const CollapsibleHeading = Heading.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      collapsed: {
        default: false,
        parseHTML: (el) => el.getAttribute('data-collapsed') === 'true',
        renderHTML: (attrs) => (attrs.collapsed ? { 'data-collapsed': 'true' } : {}),
      },
    };
  },

  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: collapsiblePluginKey,
        props: {
          decorations(state) {
            const decos: Decoration[] = [];
            const doc = state.doc;
            let hideUntilLevel: number | null = null;

            doc.forEach((node, offset) => {
              const isHeading = node.type.name === 'heading';
              const level = isHeading ? Number(node.attrs.level ?? 1) : 0;

              if (isHeading && hideUntilLevel !== null && level <= hideUntilLevel) {
                hideUntilLevel = null;
              }

              if (hideUntilLevel !== null) {
                decos.push(
                  Decoration.node(offset, offset + node.nodeSize, {
                    class: 'collapsible-hidden',
                  }),
                );
                return;
              }

              if (isHeading && level <= 3) {
                const collapsed = Boolean(node.attrs.collapsed);
                decos.push(
                  Decoration.node(offset, offset + node.nodeSize, {
                    class: 'slate-heading',
                  }),
                );
                decos.push(
                  Decoration.widget(
                    offset + 1,
                    () => {
                      const btn = document.createElement('span');
                      btn.className = 'slate-heading-toggle';
                      btn.contentEditable = 'false';
                      btn.dataset.pos = String(offset);
                      btn.setAttribute('role', 'button');
                      btn.setAttribute('aria-label', collapsed ? 'Expand section' : 'Collapse section');
                      btn.textContent = collapsed ? '▸' : '▾';
                      return btn;
                    },
                    { side: -1, key: `toggle-${offset}-${collapsed}` },
                  ),
                );
                if (collapsed) {
                  hideUntilLevel = level;
                }
              }
            });

            return DecorationSet.create(doc, decos);
          },
          handleDOMEvents: {
            mousedown(view, event) {
              const target = event.target as HTMLElement | null;
              if (!target || !target.classList.contains('slate-heading-toggle')) {
                return false;
              }
              event.preventDefault();
              event.stopPropagation();
              const posAttr = target.dataset.pos;
              if (!posAttr) return true;
              const pos = Number(posAttr);
              const node = view.state.doc.nodeAt(pos);
              if (!node || node.type.name !== 'heading') return true;
              const tr = view.state.tr.setNodeMarkup(pos, undefined, {
                ...node.attrs,
                collapsed: !node.attrs.collapsed,
              });
              view.dispatch(tr);
              return true;
            },
          },
        },
      }),
    ];
  },
});
