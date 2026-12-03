import { Component, input } from '@angular/core';
import { NgBox, NgImage, NgLabel } from '@ng-desktop/platform';

@Component({
  selector: 'app-pokemon-card',
  imports: [NgBox, NgImage, NgLabel],
  templateUrl: './pokemon-card.html',
  styleUrl: './pokemon-card.css',
})
export class PokemonCard {
  readonly name = input<string>('');
  readonly number = input<string>('');
  readonly sprite = input<string>('');
}
