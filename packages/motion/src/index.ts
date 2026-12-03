import type { RefObject } from 'react';
import gsap from 'gsap';
import { useGSAP } from '@gsap/react';
export { useReducedMotion } from './reduced';

gsap.registerPlugin(useGSAP);

export function useWorkspaceTransition(scope: RefObject<HTMLElement | null>, viewKey: string, reduced: boolean): void {
  useGSAP((_, contextSafe) => {
    if (reduced || !contextSafe) return;
    // Children can commit before the parent ref or the active native workspace exists.
    // Resolve actual scoped nodes after commit, and cancel on navigation or preference changes.
    const frame = requestAnimationFrame(contextSafe(() => {
      const targets = scope.current?.querySelectorAll<HTMLElement>('[data-animate="workspace"]:not([hidden])');
      if (!targets?.length) return;
      gsap.fromTo(targets,
        { y: 12 },
        { y: 0, duration: 0.36, ease: 'power2.out', clearProps: 'transform' });
    }));
    return () => cancelAnimationFrame(frame);
  }, { scope, dependencies: [viewKey, reduced], revertOnUpdate: true });
}
