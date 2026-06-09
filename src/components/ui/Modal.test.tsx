import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, test, vi } from 'vitest';

import { Modal } from './Modal';

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  document.body.style.overflow = '';
});

describe('Modal', () => {
  test('renders nothing when closed', () => {
    const { container } = render(
      <Modal open={false} onClose={() => {}} title="t">
        <span>body</span>
      </Modal>,
    );
    expect(container.firstChild).toBeNull();
  });

  test('renders title and children when open', () => {
    render(
      <Modal open={true} onClose={() => {}} title="Hello" description="subtitle">
        <span>body content</span>
      </Modal>,
    );
    expect(screen.getByText('Hello')).toBeInTheDocument();
    expect(screen.getByText('subtitle')).toBeInTheDocument();
    expect(screen.getByText('body content')).toBeInTheDocument();
  });

  test('closes on Escape key', () => {
    const onClose = vi.fn();
    render(
      <Modal open={true} onClose={onClose} title="t">
        <span>body</span>
      </Modal>,
    );
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  test('does not call onClose when Escape pressed while closed', () => {
    const onClose = vi.fn();
    render(
      <Modal open={false} onClose={onClose} title="t">
        <span>body</span>
      </Modal>,
    );
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).not.toHaveBeenCalled();
  });

  test('calls onClose on backdrop click', () => {
    const onClose = vi.fn();
    render(
      <Modal open={true} onClose={onClose} title="t">
        <span>body</span>
      </Modal>,
    );
    const dialog = screen.getByRole('dialog');
    fireEvent.click(dialog);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  test('does not close on inner click', () => {
    const onClose = vi.fn();
    render(
      <Modal open={true} onClose={onClose} title="t">
        <span>body</span>
      </Modal>,
    );
    fireEvent.click(screen.getByText('body'));
    expect(onClose).not.toHaveBeenCalled();
  });

  test('close button triggers onClose', () => {
    const onClose = vi.fn();
    render(
      <Modal open={true} onClose={onClose} title="t">
        <span>body</span>
      </Modal>,
    );
    fireEvent.click(screen.getByLabelText('Close'));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  test('renders footer when provided', () => {
    render(
      <Modal
        open={true}
        onClose={() => {}}
        title="t"
        footer={<button type="button">OK</button>}
      >
        <span>body</span>
      </Modal>,
    );
    expect(screen.getByText('OK')).toBeInTheDocument();
  });
});

describe('Modal portal', () => {
  test('renders into document.body, not parent container', () => {
    const { container } = render(
      <div data-testid="parent-with-overflow" style={{ overflow: 'hidden', position: 'relative' }}>
        <Modal open onClose={() => {}} title="X">
          content
        </Modal>
      </div>,
    );
    const parent = container.querySelector('[data-testid="parent-with-overflow"]')!;
    expect(parent.querySelector('[role="dialog"]')).toBeNull();
    expect(document.body.querySelector('[role="dialog"]')).not.toBeNull();
  });

  test('body scroll locked when open, restored on close', () => {
    const { rerender } = render(
      <Modal open onClose={() => {}} title="X">
        body
      </Modal>,
    );
    expect(document.body.style.overflow).toBe('hidden');
    rerender(
      <Modal open={false} onClose={() => {}} title="X">
        body
      </Modal>,
    );
    expect(document.body.style.overflow).not.toBe('hidden');
  });

  test('restores previous body overflow on unmount', () => {
    document.body.style.overflow = 'auto';
    const { unmount } = render(
      <Modal open onClose={() => {}} title="X">
        body
      </Modal>,
    );
    expect(document.body.style.overflow).toBe('hidden');
    unmount();
    expect(document.body.style.overflow).toBe('auto');
  });

  test('does not render when open=false', () => {
    render(
      <Modal open={false} onClose={() => {}} title="X">
        body
      </Modal>,
    );
    expect(document.body.querySelector('[role="dialog"]')).toBeNull();
  });

  test('size prop applies correct max-width class', () => {
    const { rerender } = render(
      <Modal open onClose={() => {}} title="X" size="sm">
        body
      </Modal>,
    );
    let dialog = document.body.querySelector('[role="dialog"] > div > div')!;
    expect(dialog.className).toContain('max-w-sm');

    rerender(
      <Modal open onClose={() => {}} title="X" size="lg">
        body
      </Modal>,
    );
    dialog = document.body.querySelector('[role="dialog"] > div > div')!;
    expect(dialog.className).toContain('max-w-lg');
  });

  test('focuses the dialog when opened', async () => {
    render(
      <Modal open onClose={() => {}} title="X">
        body
      </Modal>,
    );
    const dialog = document.body.querySelector('[role="dialog"] > div > div')!;
    await vi.waitFor(() => {
      expect(document.activeElement).toBe(dialog);
    });
  });
});
