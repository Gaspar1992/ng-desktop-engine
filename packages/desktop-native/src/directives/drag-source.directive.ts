import { Directive, ElementRef, inject, input, OnDestroy, output, Renderer2 } from '@angular/core';
import { type NativeDragStartResult } from '@ng-desktop/platform';
import { NativeDesktopService } from '../services/desktop-service';

/**
 * Standalone directive (`[ngNativeDragSource]`) that initiates an OS-native outgoing
 * drag-and-drop session (`GdkDragSource` / `NSDraggingSession` / Win32 `DoDragDrop`)
 * when a drag gesture starts on the host widget.
 */
@Directive({
  selector: '[ngNativeDragSource]',
})
export class NativeDragSourceDirective implements OnDestroy {
  private readonly desktop = inject(NativeDesktopService);

  readonly dragFiles = input<readonly string[]>([], { alias: 'ngNativeDragSource' });
  readonly dragText = input<string | undefined>(undefined);
  readonly dragMimeType = input<string | undefined>(undefined);
  readonly dragStarted = output<NativeDragStartResult>();

  private readonly unlisten: () => void;

  constructor() {
    const renderer = inject(Renderer2);
    const elRef = inject<ElementRef<unknown>>(ElementRef);
    const nativeEl = elRef.nativeElement;

    renderer.setAttribute(nativeEl, 'drag-source', 'true');
    this.unlisten = renderer.listen(nativeEl, 'dragstart', () => {
      const files = this.dragFiles();
      const text = this.dragText();
      const result = this.desktop.startDrag({
        kind: files.length > 0 ? 'files' : 'text',
        files,
        text,
        mimeType: this.dragMimeType(),
      });
      if (result.started) {
        this.dragStarted.emit(result);
      }
    });
  }

  ngOnDestroy(): void {
    this.unlisten();
  }
}
