import '@testing-library/jest-dom/vitest';
import { vi } from 'vitest';

// jsdom does not implement WebGL2; mock getContext to return null cleanly in unit tests.
Object.defineProperty(HTMLCanvasElement.prototype, 'getContext', {
  configurable: true,
  value: vi.fn(() => null),
});
