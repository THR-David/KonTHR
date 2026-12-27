# Bokföring Frontend

React + TypeScript frontend for the Swedish Bookkeeping Application.

## Tech Stack

- **Framework:** React 18
- **Language:** TypeScript 5
- **Build Tool:** Vite (with Rolldown)
- **Styling:** Tailwind CSS 3
- **State Management:** TanStack Query (React Query)
- **Desktop Shell:** Tauri v2

## Architecture

### ⚠️ Critical: API Abstraction Layer

This frontend is designed to be **migration-ready**. We can switch from Tauri (local app) to a web server with minimal changes.

**Rules:**
1. `src/api/client.ts` is the **ONLY** file that imports `@tauri-apps/api`
2. React components **NEVER** use `invoke()` directly
3. All backend communication goes through `api/client.ts`

When migrating to a web server:
- Replace `invoke()` calls with `fetch()` in `client.ts`
- No changes needed in React components! 🎉

## Project Structure

```
frontend/
├── src/
│   ├── api/
│   │   └── client.ts          # 🔒 ONLY file that imports Tauri
│   ├── components/
│   │   └── VerifierList.tsx   # Verifier list component
│   ├── types/
│   │   └── models.ts          # TypeScript interfaces (matches Rust)
│   ├── App.tsx                # Main app component
│   ├── main.tsx               # Entry point with React Query setup
│   └── index.css              # Tailwind CSS
├── package.json
├── tailwind.config.js
└── vite.config.ts
```

## Development

### Install Dependencies
```bash
npm install
```

### Run Development Server (Standalone)
```bash
npm run dev
```
This runs the frontend on http://localhost:5173 without Tauri.

### Run with Tauri
```bash
cd ../crates/tauri-app
cargo tauri dev
```
This will automatically start the Vite dev server and open the Tauri window.

### Build for Production
```bash
npm run build
```

## Type Safety

TypeScript interfaces in `src/types/models.ts` **MUST** match the Rust structs in `crates/bookkeeping_core/src/models/`.

The Rust structs use `#[serde(rename_all = "camelCase")]` to ensure field names match TypeScript conventions.

## State Management with React Query

We use TanStack Query for:
- Data fetching
- Caching
- Background updates
- Loading/error states

Example usage:
```tsx
import { useQuery } from '@tanstack/react-query';
import { getVerifiers } from '../api/client';

function MyComponent() {
  const { data, isLoading, error } = useQuery({
    queryKey: ['verifiers'],
    queryFn: () => getVerifiers(),
  });
  
  // ...
}
```

## Styling with Tailwind CSS

All styling uses Tailwind utility classes. No custom CSS files except `index.css` (which imports Tailwind).

Example:
```tsx
<button className="px-4 py-2 bg-indigo-600 text-white rounded hover:bg-indigo-700">
  Skapa verifikat
</button>
```

## Future Migration Path

To migrate to a web server (Axum):

1. **Backend:** Create `crates/axum-server` that uses `bookkeeping_core`
2. **Frontend:** Only change `src/api/client.ts`:
   ```ts
   // Replace this:
   return await invoke('list_verifiers', { series });
   
   // With this:
   const response = await fetch('/api/verifiers?series=' + series);
   return await response.json();
   ```
3. **Done!** No changes needed in components.

## Available Scripts

- `npm run dev` - Start Vite dev server
- `npm run build` - Build for production
- `npm run preview` - Preview production build
- `npm run lint` - Run ESLint (if configured)
