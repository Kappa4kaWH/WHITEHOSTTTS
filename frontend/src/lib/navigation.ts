import { createContext, useContext } from "react";
import type { PageId } from "../pages/registry";

export const NavigationContext = createContext<(page: PageId) => void>(() => {});
export const useNavigate = () => useContext(NavigationContext);
