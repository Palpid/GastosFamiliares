import { useState, useRef, useEffect, useCallback, useId, type ReactNode } from 'react';
import { flushSync } from 'react-dom';
import toast from 'react-hot-toast';
import { genericArticles } from '../api/client';
import type { GenericArticleResponse } from '../api/types';

function highlightMatch(text: string, query: string): ReactNode {
  if (!query) return text;
  const idx = text.toLowerCase().indexOf(query.toLowerCase());
  if (idx === -1) return text;
  return (
    <>
      {text.slice(0, idx)}
      <span className="combobox-highlight">{text.slice(idx, idx + query.length)}</span>
      {text.slice(idx + query.length)}
    </>
  );
}

interface ComboboxProps {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  className?: string;
}

export function Combobox({ value, onChange, placeholder = 'Buscar artículo...', className }: ComboboxProps) {
  const [query, setQuery] = useState('');
  const [items, setItems] = useState<GenericArticleResponse[]>([]);
  const [isOpen, setIsOpen] = useState(false);
  const [creating, setCreating] = useState(false);
  // WCAG 2.2 4.1.2 (T08/051): highlighted option for keyboard navigation (ArrowUp/ArrowDown),
  // -1 means "no option highlighted" (input text itself is the current selection).
  const [highlightedIndex, setHighlightedIndex] = useState(-1);
  // T-ticket-lines-last-row: cuando el combobox está en la última fila de una tabla con
  // overflow (p. ej. la tabla de líneas del ticket, con overflowX que fuerza overflowY:auto
  // implícito), el desplegable absoluto se sale por abajo y el contenedor lo recorta. Se abre
  // hacia arriba cuando no hay sitio debajo, dentro del ancestro con scroll real.
  const [openUpward, setOpenUpward] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);
  const listboxId = useId();

  const updateOpenDirection = useCallback(() => {
    const el = containerRef.current;
    if (!el) return;
    let scrollParent: HTMLElement = document.documentElement;
    let node = el.parentElement;
    while (node && node !== document.body) {
      const style = getComputedStyle(node);
      if (/(auto|scroll|hidden)/.test(style.overflowY) || /(auto|scroll|hidden)/.test(style.overflowX)) {
        scrollParent = node;
        break;
      }
      node = node.parentElement;
    }
    const rect = el.getBoundingClientRect();
    const boundaryBottom = scrollParent === document.documentElement
      ? window.innerHeight
      : scrollParent.getBoundingClientRect().bottom;
    const DROPDOWN_MAX_HEIGHT = 200; // debe coincidir con .combobox-dropdown max-height
    setOpenUpward(boundaryBottom - rect.bottom < DROPDOWN_MAX_HEIGHT);
  }, []);

  // Load all generic articles once
  useEffect(() => {
    genericArticles.getAll().then(setItems).catch(() => {});
  }, []);

  // Close dropdown on outside click
  useEffect(() => {
    function handleClick(e: MouseEvent) {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setIsOpen(false);
      }
    }
    document.addEventListener('mousedown', handleClick);
    return () => document.removeEventListener('mousedown', handleClick);
  }, []);

  const filtered = query.length >= 2
    ? items.filter((item) => item.name.toLowerCase().includes(query.toLowerCase()))
    : [];

  const handleSelect = useCallback((item: GenericArticleResponse) => {
    onChange(item.name);
    setQuery('');
    setIsOpen(false);
  }, [onChange]);

  const handleInputChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const val = e.target.value;
    setQuery(val);
    setHighlightedIndex(-1);
    onChange(''); // clear selected value while searching
    if (val.length >= 2) {
      updateOpenDirection();
      setIsOpen(true);
    } else {
      setIsOpen(false);
    }
  };

  const handleFocus = () => {
    if (query.length >= 2) {
      updateOpenDirection();
      setIsOpen(true);
    }
  };

  // T11/051: defensive fallback for the rare case focus leaves the input some way other
  // than Tab/Shift+Tab (which `handleKeyDown` below closes synchronously via `flushSync`,
  // to avoid racing the browser's native Tab focus-traversal) or a click on one of this
  // component's own options/outside-click target (already handled elsewhere: option
  // clicks keep DOM focus on the input via `onMouseDown` preventDefault, and the outside-
  // `mousedown` listener above already closes for clicks outside `containerRef`). Deferred
  // to a macrotask purely so it never fights those more specific, synchronous paths.
  const handleBlur = () => {
    setTimeout(() => {
      setIsOpen(false);
      setHighlightedIndex(-1);
    }, 0);
  };

  // WCAG 2.2 4.1.2 (T08/051): standard ARIA 1.2 combobox keyboard pattern. "Options" are the
  // filtered article buttons plus the trailing "create new" button when it's rendered (query
  // length >= 2) — same set/order the JSX below renders, so index i < filtered.length is an
  // existing article and i === filtered.length is "create new".
  const totalOptions = filtered.length + (query.length >= 2 ? 1 : 0);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowDown' && !isOpen && query.length >= 2) {
      e.preventDefault();
      updateOpenDirection();
      setIsOpen(true);
      setHighlightedIndex(0);
      return;
    }
    // T11/051: handle Tab/Shift+Tab explicitly instead of relying on `onBlur` alone.
    // Closing the dropdown via a plain `setState` in `onBlur` (even deferred to a
    // macrotask) was empirically observed to race the browser's own native Tab
    // focus-traversal — Tab out of the input ended up landing on the dropdown's
    // `role="listbox"` container itself, or on `<body>`, instead of the next real
    // form field. `flushSync` forces the dropdown's DOM to actually be removed
    // *before* this handler returns, so by the time the browser performs Tab's
    // default action (immediately after, since we don't `preventDefault`), it's
    // choosing the next focusable element against the already-updated DOM.
    if (e.key === 'Tab') {
      if (isOpen) {
        flushSync(() => {
          setIsOpen(false);
          setHighlightedIndex(-1);
        });
      }
      return;
    }
    if (!isOpen || totalOptions === 0) return;
    switch (e.key) {
      case 'ArrowDown':
        e.preventDefault();
        setHighlightedIndex((prev) => (prev + 1) % totalOptions);
        break;
      case 'ArrowUp':
        e.preventDefault();
        setHighlightedIndex((prev) => (prev - 1 + totalOptions) % totalOptions);
        break;
      case 'Enter':
        if (highlightedIndex === -1) break;
        e.preventDefault();
        if (highlightedIndex < filtered.length) {
          handleSelect(filtered[highlightedIndex]);
        } else {
          handleCreateNew();
        }
        break;
      case 'Escape':
        e.preventDefault();
        setIsOpen(false);
        setHighlightedIndex(-1);
        break;
    }
  };

  const handleCreateNew = async () => {
    if (!query.trim()) return;
    setCreating(true);
    try {
      const newArticle = await genericArticles.create({
        name: query.trim(),
        categoryId: 1,
        origin: 'Manual',
        isActive: true,
      });
      setItems((prev) => [...prev, newArticle]);
      onChange(newArticle.name);
      setQuery('');
      setIsOpen(false);
      toast.success(`Artículo "${newArticle.name}" creado`);
    } catch {
      toast.error('Error al crear artículo');
    } finally {
      setCreating(false);
    }
  };

  // Display: show query when actively searching, otherwise show current value
  const displayValue = query || value;

  return (
    <div ref={containerRef} className={`combobox ${className ?? ''}`}>
      <div className="combobox-input-wrap">
        <input
          type="text"
          className="combobox-input"
          role="combobox"
          aria-expanded={isOpen}
          aria-controls={listboxId}
          aria-autocomplete="list"
          aria-activedescendant={highlightedIndex >= 0 ? `${listboxId}-option-${highlightedIndex}` : undefined}
          value={displayValue}
          onChange={handleInputChange}
          onFocus={handleFocus}
          onBlur={handleBlur}
          onKeyDown={handleKeyDown}
          placeholder={placeholder}
        />
        {value && !query && (
          <button
            className="combobox-clear"
            onClick={() => { onChange(''); setQuery(''); setIsOpen(false); }}
            title="Limpiar"
          >
            ×
          </button>
        )}
      </div>

      {isOpen && (
        <div className={`combobox-dropdown ${openUpward ? 'combobox-dropdown--up' : ''}`} role="listbox" id={listboxId}>
          {filtered.length === 0 && query.length >= 2 && (
            <div className="combobox-empty">Sin resultados</div>
          )}
          {filtered.map((item, i) => (
            <button
              key={item.id}
              id={`${listboxId}-option-${i}`}
              className="combobox-option"
              role="option"
              tabIndex={-1}
              data-active={highlightedIndex === i}
              aria-selected={highlightedIndex === i}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => handleSelect(item)}
            >
              {highlightMatch(item.name, query)}
            </button>
          ))}
          {query.length >= 2 && (
            <button
              id={`${listboxId}-option-${filtered.length}`}
              className="combobox-option combobox-create"
              role="option"
              tabIndex={-1}
              data-active={highlightedIndex === filtered.length}
              aria-selected={highlightedIndex === filtered.length}
              onMouseDown={(e) => e.preventDefault()}
              onClick={handleCreateNew}
              disabled={creating}
            >
              {creating ? 'Creando...' : <>Crear nuevo artículo: "<span className="combobox-highlight">{query}</span>"</>}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
