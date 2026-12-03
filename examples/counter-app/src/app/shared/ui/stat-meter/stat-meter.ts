import { Component, input } from '@angular/core';
import { NgBox, NgLabel, NgLevelBar } from '@ng-desktop/platform';

@Component({
  selector: 'app-stat-meter',
  imports: [NgBox, NgLabel, NgLevelBar],
  templateUrl: './stat-meter.html',
  styleUrl: './stat-meter.css',
})
export class StatMeter {
  readonly label = input.required<string>();
  readonly value = input.required<number>();
}
