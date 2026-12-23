// We import the required modules lazily elsewhere.
import './polyfill';
import express from 'express';

/** Import required modules before calling this. */
export const app = express();

// Load the required data once per process.
export const users = [];
