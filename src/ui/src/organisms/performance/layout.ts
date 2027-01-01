import { ROW_H, TOP_ROW_H } from '../../lib/rowGeometry';

/** In px: the heads, `rows` rows and the create row, which is as high as the others. */
export const padsHeight = (rows: number) => TOP_ROW_H + (rows + 1) * ROW_H;
