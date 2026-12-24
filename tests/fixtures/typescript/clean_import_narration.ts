// We import the required modules lazily elsewhere.
import './polyfill';
import express from 'express';

/** Import required modules before calling this. */
export const app = express();

// Load the required data once per process.
export const users = [];

// Load required components on demand to keep the first page small.
export const lazy = () => import('./editor');

// Each plugin file stands alone and has to
// import the required modules on its own.
export const plugins = [lazy];
