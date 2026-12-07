import { Component, signal } from '@angular/core';
import { createNativeTestHarness, provideNativeTesting } from '@ng-desktop/testing';
import {
  defaultHtmlTagResolver,
  NATIVE_UI_DIRECTIVES,
  NativeContainerDirective,
  NativeInputWidgetDirective,
  NativeMediaAndMeterDirective,
  NativeTextWidgetDirective,
  resolveHtmlInputNativeTag,
} from '../index';

describe('platform-native widget directives and HTML tag resolution', () => {
  it('binds typed signal inputs across text, media, input, numeric, popover, window, and list directives', () => {
    @Component({
      imports: [NATIVE_UI_DIRECTIVES],
      template: `
        <ng-window [title]="title()" [width]="800" [height]="600" [resizable]="true">
          <ng-box orientation="vertical" [spacing]="8" [hexpand]="true" [vexpand]="true">
            <ng-label
              [text]="labelText()"
              [wrap]="true"
              [selectable]="false"
              ellipsize="end"
            ></ng-label>
            <ng-button label="Run" (clicked)="clickedCount.set(clickedCount() + 1)"></ng-button>
            <ng-image src="asset://logo.png" alt="Logo"></ng-image>
            <ng-progress-bar [value]="0.5" [indeterminate]="false"></ng-progress-bar>
            <ng-spinner [spinning]="true"></ng-spinner>
            <ng-entry
              [text]="entryVal()"
              placeholder="Type..."
              [editable]="true"
              [monospace]="false"
            ></ng-entry>
            <ng-password-entry [show-peek-icon]="true"></ng-password-entry>
            <ng-switch [active]="true"></ng-switch>
            <ng-slider [value]="50" [min]="0" [max]="100" [step]="5"></ng-slider>
            <ng-popover [open]="popoverOpen()" position="bottom"></ng-popover>
            <ng-menu [open]="false" position="bottom" [has-arrow]="true"></ng-menu>
            <ng-flow orientation="horizontal" [spacing]="6" [homogeneous]="true"></ng-flow>
            <ng-stack visible-child="page1" transition="slide"></ng-stack>
            <ng-paned orientation="horizontal" [position]="240"></ng-paned>
            <ng-dialog title="Confirm" [preventClose]="true"></ng-dialog>
            <ng-clamp [max-size]="600"></ng-clamp>
            <ng-expander label="More" [expanded]="true"></ng-expander>
            <ng-spin-button [value]="5" [min]="0" [max]="10"></ng-spin-button>
            <ng-level-bar [value]="0.7"></ng-level-bar>
            <ng-list selection-mode="single" [show-separators]="true"></ng-list>
          </ng-box>
        </ng-window>
      `,
    })
    class DirectivesHostComponent {
      readonly title = signal('Main Window');
      readonly labelText = signal('Initial Label');
      readonly entryVal = signal('hello');
      readonly popoverOpen = signal(false);
      readonly clickedCount = signal(0);
    }

    const harness = createNativeTestHarness(DirectivesHostComponent, {
      providers: [provideNativeTesting()],
    });

    harness.detectChanges();

    const win = harness.getByTag('ng-window');
    expect(win).toBeDefined();
    expect(harness.getByTag('ng-label').text).toBe('Initial Label');
    expect(harness.getByTag('ng-entry').attributes['placeholder']).toBe('Type...');
    expect(harness.getByTag('ng-password-entry').attributes['show-peek-icon']).toBe('true');

    harness.fixture.componentInstance.title.set('Updated Window');
    harness.fixture.componentInstance.labelText.set('Updated Label');
    harness.fixture.componentInstance.popoverOpen.set(true);
    harness.detectChanges();

    expect(harness.getByTag('ng-label').text).toBe('Updated Label');
    expect(harness.getByTag('ng-popover').attributes['open']).toBe('true');

    harness.click(harness.getByTag('ng-button'));
    expect(harness.fixture.componentInstance.clickedCount()).toBe(1);
  });

  it('resolves HTML input types and container descriptors via HtmlTagResolver', () => {
    expect(resolveHtmlInputNativeTag('checkbox')).toBe('ng-check-button');
    expect(resolveHtmlInputNativeTag('range')).toBe('ng-slider');
    expect(resolveHtmlInputNativeTag('password')).toBe('ng-password-entry');
    expect(resolveHtmlInputNativeTag('search')).toBe('ng-search-entry');
    expect(resolveHtmlInputNativeTag('number')).toBe('ng-spin-button');
    expect(resolveHtmlInputNativeTag('switch')).toBe('ng-switch');
    expect(resolveHtmlInputNativeTag('text')).toBe('ng-entry');
    expect(
      defaultHtmlTagResolver.resolve({
        tag: 'div',
      }),
    ).toBe('ng-box');

    expect(
      defaultHtmlTagResolver.resolve({
        tag: 'div',
        style: 'display: grid; gap: 8px;',
      }),
    ).toBe('ng-grid');
    expect(
      defaultHtmlTagResolver.resolve({
        tag: 'div',
        style: 'overflow: auto;',
      }),
    ).toBe('ng-scroll');
  });

  it('binds legacy/grouped NativeTextWidgetDirective, NativeMediaAndMeterDirective, and NativeInputWidgetDirective', () => {
    @Component({
      imports: [
        NativeContainerDirective,
        NativeTextWidgetDirective,
        NativeMediaAndMeterDirective,
        NativeInputWidgetDirective,
      ],
      template: `
        <gtk-box>
          <gtk-label text="Grouped" [wrap]="true"></gtk-label>
          <gtk-picture src="asset://a.png" alt="A"></gtk-picture>
          <gtk-progress-bar [value]="0.4" [min]="0" [max]="1"></gtk-progress-bar>
          <gtk-entry placeholder="E" [editable]="true"></gtk-entry>
        </gtk-box>
      `,
    })
    class GroupedDirectivesHost {}

    const harness = createNativeTestHarness(GroupedDirectivesHost, {
      providers: [provideNativeTesting()],
    });
    harness.detectChanges();
    expect(harness.getByTag('gtk-label').text).toBe('Grouped');
    expect(harness.getByTag('gtk-entry').attributes['placeholder']).toBe('E');
  });
});
