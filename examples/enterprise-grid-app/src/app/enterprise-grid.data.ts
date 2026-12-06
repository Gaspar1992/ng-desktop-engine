import type { NativeGridColumnDef } from '@ng-desktop/grid';

export interface EnterpriseOrderRow {
  id: number;
  account: string;
  region: 'NA' | 'EU' | 'LATAM' | 'APAC';
  status: 'Paid' | 'Pending' | 'Review';
  amount: number;
  owner: string;
}

const REGIONS: readonly EnterpriseOrderRow['region'][] = ['NA', 'EU', 'LATAM', 'APAC'];
const STATUSES: readonly EnterpriseOrderRow['status'][] = ['Paid', 'Pending', 'Review'];
const OWNERS = ['Ada', 'Alan', 'Grace', 'Linus', 'Margaret'] as const;

/** Generates deterministic enterprise order rows for virtualized grid stress & UX testing. */
export function createSampleOrders(count = 2500): EnterpriseOrderRow[] {
  return Array.from({ length: count }, (_, idx) => {
    const id = idx + 1;
    return {
      id,
      account: `Acme Corp #${id}`,
      region: REGIONS[idx % REGIONS.length]!,
      status: STATUSES[idx % STATUSES.length]!,
      amount: 250 + ((idx * 137) % 9750),
      owner: OWNERS[idx % OWNERS.length]!,
    };
  });
}

export const ENTERPRISE_GRID_COLUMNS: readonly NativeGridColumnDef<EnterpriseOrderRow>[] = [
  {
    id: 'id',
    header: 'Order ID',
    accessorKey: 'id',
    width: 96,
    minWidth: 72,
    maxWidth: 160,
    pinned: 'left',
    sortable: true,
    resizable: true,
  },
  {
    id: 'account',
    header: 'Account',
    accessorKey: 'account',
    width: 220,
    minWidth: 120,
    maxWidth: 420,
    sortable: true,
    resizable: true,
    editable: true,
  },
  {
    id: 'region',
    header: 'Region',
    accessorKey: 'region',
    width: 100,
    sortable: true,
    resizable: true,
  },
  {
    id: 'status',
    header: 'Status',
    accessorKey: 'status',
    width: 110,
    sortable: true,
    resizable: true,
  },
  {
    id: 'amount',
    header: 'Amount ($)',
    accessorKey: 'amount',
    width: 130,
    minWidth: 90,
    maxWidth: 240,
    sortable: true,
    resizable: true,
    editable: true,
    formatter: (value) => `$${Number(value ?? 0)}`,
    parseValue: (raw, prev) => {
      const parsed = Number(raw.replace(/[^0-9.-]/g, ''));
      return Number.isFinite(parsed) ? parsed : prev;
    },
  },
  {
    id: 'owner',
    header: 'Owner',
    accessorKey: 'owner',
    width: 120,
    pinned: 'right',
    sortable: true,
  },
];

/** Parses `nggrid://order/<id>` deep links into a 1-based order ID. */
export function parseDeepLinkOrderId(url: string): number | null {
  const match = url.trim().match(/^nggrid:\/\/order\/(\d+)$/i);
  if (!match) {
    return null;
  }
  const id = Number(match[1]);
  return Number.isInteger(id) && id > 0 ? id : null;
}
