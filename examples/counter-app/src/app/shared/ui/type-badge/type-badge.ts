import { Component, input } from '@angular/core';
import { NgLabel } from '@ng-desktop/platform';

@Component({
  selector: 'app-type-badge',
  imports: [NgLabel],
  templateUrl: './type-badge.html',
  styleUrl: './type-badge.css',
})
export class TypeBadge {
  readonly type = input<string>('');
  readonly badgeClass = input<string>('badge-normal');
}
